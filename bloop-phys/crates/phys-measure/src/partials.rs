//! Per-partial analysis of a single instrument note.
//!
//! Input: mono note recording. Output: per-partial frequency, amplitude and
//! decay features (`NoteAnalysis`) that map directly onto physical model
//! parameters — the diagnostic core of the calibration loop.
//!
//! Pipeline (design doc 2026-07-06-partial-tracking-design.md §5):
//!   onset detection → f0+B joint estimation → per-partial heterodyne
//!   envelopes → decay fitting (M0) → attack spectrum → `NoteAnalysis`.
//!
//! Offline analysis — not hot path; heap allocation is fine.

use std::fmt;

use crate::decay_fit::DecayFitError;

use realfft::RealFftPlanner;

/// RMS window for onset detection (design §5.1).
const ONSET_RMS_WINDOW_SECS: f64 = 0.010;

/// Onset threshold relative to the peak RMS level (design §5.1: peak − 40 dB).
const ONSET_THRESHOLD_DB: f64 = -40.0;

/// Spectral estimation segment: 1 s gives ≤ 0.7 Hz bins after zero-padding
/// while early decay keeps all partials present.
const F0B_SEGMENT_SECS: f64 = 1.0;

/// Below this the spectrum cannot resolve neighbouring partials at all.
const F0B_MIN_SEGMENT_SECS: f64 = 0.1;

/// Peak search window around each predicted partial frequency
/// (design §5.2: ±50 cents covers Railsback stretch and B drift).
const PEAK_SEARCH_CENTS: f64 = 50.0;

/// Maximum number of partials measured (design §5.2).
const MAX_PARTIALS: usize = 30;

/// Partials above this fraction of Nyquist are skipped (rolloff bias).
const NYQUIST_FRACTION: f64 = 0.9;

/// Peaks weaker than the spectrum maximum minus this are treated as noise
/// and excluded from the inharmonicity regression.
const PEAK_MIN_REL_DB: f64 = 80.0;

/// Zero-padding factor for the FFT: interpolation error of the parabolic
/// peak refinement drops well below 0.01 bin at 4×.
const FFT_ZERO_PAD_FACTOR: usize = 4;

/// Per-note analysis failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisError {
    /// Not enough signal after the onset to analyze.
    SignalTooShort,
    /// No onset found (silent input).
    NoOnset,
    /// No usable fundamental near the MIDI prior.
    F0NotFound,
    /// Decay fitting failed on a partial envelope.
    DecayFit(DecayFitError),
}

impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SignalTooShort => write!(f, "signal too short to analyze"),
            Self::NoOnset => write!(f, "no onset found in signal"),
            Self::F0NotFound => write!(f, "no fundamental found near MIDI prior"),
            Self::DecayFit(e) => write!(f, "decay fit failed: {e}"),
        }
    }
}

impl std::error::Error for AnalysisError {}

impl From<DecayFitError> for AnalysisError {
    fn from(e: DecayFitError) -> Self {
        Self::DecayFit(e)
    }
}

/// One measured spectral peak, refined by parabolic interpolation.
#[derive(Debug, Clone, Copy)]
pub struct PartialPeak {
    /// Partial number n (1 = fundamental).
    pub index: usize,
    /// Interpolated peak frequency in Hz.
    pub freq_hz: f64,
    /// Interpolated peak magnitude in dB (arbitrary reference).
    pub mag_db: f64,
}

/// Joint estimate of fundamental and inharmonicity from the stiff-string
/// relation f_n = n·f0·√(1 + B·n²) (Galembo & Askenfelt 1999).
#[derive(Debug, Clone)]
pub struct F0BEstimate {
    pub f0_hz: f64,
    pub b_coefficient: f64,
    /// The measured peaks the estimate is based on.
    pub peaks: Vec<PartialPeak>,
}

/// First sample index where the 10 ms RMS envelope rises above
/// peak − 40 dB, or `None` for (near-)silent input.
///
/// Reports the trailing edge of the first window that crosses the
/// threshold: that is where the new energy actually arrived, so the bias is
/// a few samples late rather than a full window early.
pub fn detect_onset(signal: &[f64], sample_rate: f64) -> Option<usize> {
    let win = (ONSET_RMS_WINDOW_SECS * sample_rate).round() as usize;
    if win == 0 || signal.len() < win {
        return None;
    }

    // Running sum of squares; window i covers signal[i .. i + win].
    let sumsq_iter = |signal: &[f64]| {
        let mut sumsq: f64 = signal[..win].iter().map(|s| s * s).sum();
        let deltas: Vec<f64> = (1..=signal.len() - win)
            .map(|i| {
                sumsq += signal[i + win - 1] * signal[i + win - 1]
                    - signal[i - 1] * signal[i - 1];
                sumsq.max(0.0) // running subtraction may drift slightly negative
            })
            .collect();
        std::iter::once(signal[..win].iter().map(|s| s * s).sum::<f64>()).chain(deltas)
    };

    let peak_power = sumsq_iter(signal).fold(0.0_f64, f64::max);
    if peak_power <= 0.0 {
        return None; // digital silence
    }
    // RMS threshold of −40 dB is a power ratio of 10^(−40/10) = 1e-4.
    let threshold = peak_power * 10.0_f64.powf(ONSET_THRESHOLD_DB / 10.0);

    sumsq_iter(signal)
        .position(|p| p >= threshold)
        .map(|i| i + win - 1)
}

/// Estimate f0 and B for a note whose MIDI number is known a priori.
/// `signal` must start at the onset (see `detect_onset`).
///
/// Linearization: f_n²/n² = f0² + (f0²·B)·n², so regressing y = (f_n/n)²
/// on x = n² gives f0 = √intercept and B = slope/intercept. Two passes:
/// the fitted (f0, B) re-centre the peak search windows once (design §5.2).
pub fn estimate_f0_b(
    signal: &[f64],
    sample_rate: f64,
    midi: u8,
) -> Result<F0BEstimate, AnalysisError> {
    let seg_len = ((F0B_SEGMENT_SECS * sample_rate) as usize).min(signal.len());
    if (seg_len as f64) < F0B_MIN_SEGMENT_SECS * sample_rate {
        return Err(AnalysisError::SignalTooShort);
    }

    let (spec_db, bin_hz) = magnitude_spectrum_db(&signal[..seg_len], sample_rate);
    let spec_max_db = spec_db.iter().copied().fold(f64::MIN, f64::max);
    let freq_limit = NYQUIST_FRACTION * sample_rate / 2.0;

    let f_expected = 440.0 * (((midi as f64) - 69.0) / 12.0).exp2();
    let (f0_rough, _) = find_peak(&spec_db, bin_hz, f_expected, PEAK_SEARCH_CENTS)
        .ok_or(AnalysisError::F0NotFound)?;

    // Progressive tracking (Galembo & Askenfelt 1999): a fixed harmonic
    // grid loses high partials — at B ≈ 0.001 partial 20 sits several
    // hundred cents sharp of 20·f0, far outside any sane search window.
    // Instead, refit (f0, B) after each newly measured peak and predict
    // the next window from the current fit, so the windows track the
    // stretch as evidence accumulates.
    let mut f0 = f0_rough;
    let mut b = 0.0_f64;
    let mut peaks: Vec<PartialPeak> = Vec::new();
    for n in 1..=MAX_PARTIALS {
        let nf = n as f64;
        let predicted = nf * f0 * (1.0 + b * nf * nf).sqrt();
        if predicted >= freq_limit {
            break;
        }
        let Some((freq_hz, mag_db)) = find_peak(&spec_db, bin_hz, predicted, PEAK_SEARCH_CENTS)
        else {
            continue;
        };
        if mag_db < spec_max_db - PEAK_MIN_REL_DB {
            continue;
        }
        peaks.push(PartialPeak {
            index: n,
            freq_hz,
            mag_db,
        });
        if let Some((new_f0, new_b)) = fit_f0_b(&peaks) {
            f0 = new_f0;
            b = new_b;
        }
    }

    let (f0, b) = fit_f0_b(&peaks).ok_or(AnalysisError::F0NotFound)?;
    Ok(F0BEstimate {
        f0_hz: f0,
        b_coefficient: b,
        peaks,
    })
}

/// Fit (f0, B) to measured peaks via the linearized stiff-string relation;
/// `None` while underdetermined (< 3 peaks) or numerically degenerate.
fn fit_f0_b(peaks: &[PartialPeak]) -> Option<(f64, f64)> {
    let points: Vec<(f64, f64)> = peaks
        .iter()
        .map(|p| {
            let nf = p.index as f64;
            (nf * nf, (p.freq_hz / nf) * (p.freq_hz / nf))
        })
        .collect();
    let (slope, intercept) = linreg(&points)?;
    if intercept <= 0.0 {
        return None;
    }
    Some((intercept.sqrt(), (slope / intercept).max(0.0)))
}

/// Hann-windowed, zero-padded magnitude spectrum in dB.
fn magnitude_spectrum_db(segment: &[f64], sample_rate: f64) -> (Vec<f64>, f64) {
    let fft_len = (segment.len() * FFT_ZERO_PAD_FACTOR).next_power_of_two();
    let mut buf = vec![0.0; fft_len];
    let denom = (segment.len() - 1).max(1) as f64;
    for (i, (out, &s)) in buf.iter_mut().zip(segment).enumerate() {
        let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / denom).cos();
        *out = s * w;
    }
    let fft = RealFftPlanner::<f64>::new().plan_fft_forward(fft_len);
    let mut spectrum = fft.make_output_vec();
    fft.process(&mut buf, &mut spectrum)
        .expect("buffer lengths match plan");
    let spec_db: Vec<f64> = spectrum
        .iter()
        .map(|c| 20.0 * c.norm().max(1e-300).log10())
        .collect();
    (spec_db, sample_rate / fft_len as f64)
}

/// Strongest bin within ±`cents` of `center_hz`, refined by fitting a
/// parabola through the peak bin and its neighbours in dB (quadratic
/// interpolation of spectral peaks, JOS SASP).
fn find_peak(spec_db: &[f64], bin_hz: f64, center_hz: f64, cents: f64) -> Option<(f64, f64)> {
    let lo = ((center_hz * (-cents / 1200.0).exp2() / bin_hz).floor() as usize).max(1);
    let hi = ((center_hz * (cents / 1200.0).exp2() / bin_hz).ceil() as usize).min(spec_db.len() - 2);
    if lo > hi {
        return None;
    }
    let k = (lo..=hi).max_by(|&a, &b| spec_db[a].total_cmp(&spec_db[b]))?;
    let (alpha, beta, gamma) = (spec_db[k - 1], spec_db[k], spec_db[k + 1]);
    let denom = alpha - 2.0 * beta + gamma;
    let p = if denom.abs() < 1e-12 {
        0.0
    } else {
        (0.5 * (alpha - gamma) / denom).clamp(-0.5, 0.5)
    };
    let freq_hz = (k as f64 + p) * bin_hz;
    let mag_db = beta - 0.25 * (alpha - gamma) * p;
    Some((freq_hz, mag_db))
}

/// Least-squares line through `points`; `None` if underdetermined.
fn linreg(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    if points.len() < 3 {
        return None;
    }
    let n = points.len() as f64;
    let x_mean = points.iter().map(|(x, _)| x).sum::<f64>() / n;
    let y_mean = points.iter().map(|(_, y)| y).sum::<f64>() / n;
    let mut sxx = 0.0;
    let mut sxy = 0.0;
    for &(x, y) in points {
        sxx += (x - x_mean) * (x - x_mean);
        sxy += (x - x_mean) * (y - y_mean);
    }
    if sxx <= 0.0 {
        return None;
    }
    let slope = sxy / sxx;
    Some((slope, y_mean - slope * x_mean))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 44_100.0;

    /// Decaying sine preceded by `silence_secs` of digital silence.
    fn tone_after_silence(silence_secs: f64, freq_hz: f64, dur_secs: f64) -> Vec<f64> {
        let n_sil = (silence_secs * SR) as usize;
        let n_tone = (dur_secs * SR) as usize;
        let mut out = vec![0.0; n_sil];
        out.extend((0..n_tone).map(|i| {
            let t = i as f64 / SR;
            (2.0 * std::f64::consts::PI * freq_hz * t).sin() * (-t / 0.5).exp()
        }));
        out
    }

    #[test]
    fn finds_onset_after_leading_silence() {
        // Spec: onset within 10 ms of the true position (1.0 s).
        let signal = tone_after_silence(1.0, 440.0, 2.0);
        let onset = detect_onset(&signal, SR).unwrap();
        let err_secs = (onset as f64 / SR - 1.0).abs();
        assert!(err_secs < 0.010, "onset off by {err_secs} s");
    }

    #[test]
    fn silence_has_no_onset() {
        let signal = vec![0.0; 44_100];
        assert_eq!(detect_onset(&signal, SR), None);
    }

    /// Stiff-string spectrum: f_n = n·f0·√(1 + B·n²), amplitudes 1/n,
    /// common exponential decay. Starts at t = 0 (already onset-trimmed).
    fn stiff_string_signal(f0: f64, b: f64, num_partials: usize, dur_secs: f64) -> Vec<f64> {
        let n_samples = (dur_secs * SR) as usize;
        (0..n_samples)
            .map(|i| {
                let t = i as f64 / SR;
                (1..=num_partials)
                    .map(|n| {
                        let nf = n as f64;
                        let fn_hz = nf * f0 * (1.0 + b * nf * nf).sqrt();
                        (2.0 * std::f64::consts::PI * fn_hz * t).sin() * (-t / 0.8).exp() / nf
                    })
                    .sum()
            })
            .collect()
    }

    fn cents_between(a_hz: f64, b_hz: f64) -> f64 {
        1200.0 * (a_hz / b_hz).log2()
    }

    #[test]
    fn recovers_inharmonicity_coefficient() {
        // Spec: 20-partial stiff string, B = 0.0012 → B̂ relative error < 5%.
        let signal = stiff_string_signal(440.0, 0.0012, 20, 2.0);
        let est = estimate_f0_b(&signal, SR, 69).unwrap();
        assert!(
            (est.b_coefficient - 0.0012).abs() / 0.0012 < 0.05,
            "B̂ = {} (want 0.0012 ±5%)",
            est.b_coefficient
        );
        assert!(
            cents_between(est.f0_hz, 440.0).abs() < 1.0,
            "f0̂ = {} Hz (want 440 ±1 cent)",
            est.f0_hz
        );
    }

    #[test]
    fn locks_onto_detuned_f0_within_prior_window() {
        // Spec: f0 shifted +30 cents from the MIDI prior (Railsback-scale
        // detuning) must still be found, not snapped to the nominal pitch.
        let f0_true = 440.0 * (30.0_f64 / 1200.0).exp2();
        let signal = stiff_string_signal(f0_true, 0.0012, 20, 2.0);
        let est = estimate_f0_b(&signal, SR, 69).unwrap();
        assert!(
            cents_between(est.f0_hz, f0_true).abs() < 1.0,
            "f0̂ = {} Hz (want {f0_true} ±1 cent)",
            est.f0_hz
        );
    }

    #[test]
    fn too_short_signal_is_error() {
        let signal = stiff_string_signal(440.0, 0.0012, 20, 0.02);
        assert!(matches!(
            estimate_f0_b(&signal, SR, 69),
            Err(AnalysisError::SignalTooShort)
        ));
    }
}
