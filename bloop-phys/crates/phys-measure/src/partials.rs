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

use crate::decay_fit::{self, DecayFitError};

use realfft::RealFftPlanner;
use serde::{Deserialize, Serialize};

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
                sumsq += signal[i + win - 1] * signal[i + win - 1] - signal[i - 1] * signal[i - 1];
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
    let hi =
        ((center_hz * (cents / 1200.0).exp2() / bin_hz).ceil() as usize).min(spec_db.len() - 2);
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

/// Output rate of partial envelopes: 1 kHz keeps decay fitting cheap while
/// remaining far above any envelope bandwidth of interest (≤ 50 Hz cutoff).
const ENVELOPE_RATE_HZ: f64 = 1000.0;

/// Analysis length cap after onset (design §5.1).
const MAX_ANALYSIS_SECS: f64 = 10.0;

/// Skip after onset before decay fitting: the attack transient is not
/// exponential decay (design §5.4).
const ATTACK_SKIP_SECS: f64 = 0.030;

/// Heterodyne low-pass cutoff: min(f0/3, this) (design §5.3).
const MAX_ENVELOPE_CUTOFF_HZ: f64 = 50.0;

/// Noise floor estimate: median level of this trailing fraction of the
/// envelope. Rooms/quantization set a floor; the +6 dB margin in
/// `fit_decay_with_floor` covers estimate error.
const FLOOR_ESTIMATE_TAIL_FRACTION: f64 = 0.05;

/// T60 values are clamped here before storage: keeps JSON finite while
/// still ranking as "effectively never decays" in any loss.
const T60_CLAMP_SECS: f64 = 1e4;

/// Per-partial measurement (design doc §4).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PartialTrack {
    /// Partial number n (1 = fundamental).
    pub index: usize,
    /// Measured frequency in Hz.
    pub freq_hz: f64,
    /// Deviation from the ideal harmonic n·f0 in cents — the direct
    /// expression of inharmonicity.
    pub cents_dev: f64,
    /// Initial level in dB, relative to the strongest partial (= 0 dB).
    pub initial_db: f64,
    /// Prompt decay T60 in seconds.
    pub t60_prompt: f64,
    /// Aftersound T60 in seconds; `None` for single-segment decay.
    pub t60_after: Option<f64>,
    /// Dual-decay knee in seconds from onset; `None` for single-segment.
    pub knee_secs: Option<f64>,
    /// Continuous evidence for the dual-decay model in [0, 1]
    /// (`decay_fit::SoftDecayFit::dual_weight`). Losses use this instead
    /// of knee presence/absence so they stay continuous where model
    /// selection would switch.
    pub dual_weight: f64,
}

/// Full analysis of one note at one velocity (design doc §4).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct NoteAnalysis {
    pub midi: u8,
    /// Velocity layer label (Salamander 1–16, or MIDI velocity for synth).
    pub velocity: u8,
    /// Measured fundamental in Hz.
    pub f0_hz: f64,
    /// Fitted inharmonicity coefficient.
    pub b_coefficient: f64,
    pub partials: Vec<PartialTrack>,
    /// 1/3-octave attack band energies, dB (see `attack_bands_db`).
    pub attack_bands_db: Vec<f64>,
}

/// Analyze one note recording. `midi` is a prior — we always know which
/// note is being analyzed (design §4).
///
/// Partials whose envelope cannot be fit (e.g. entirely under the noise
/// floor) are skipped rather than failing the whole note: batch analysis
/// of 88 keys must not die on one weak partial.
pub fn analyze_note(
    signal: &[f64],
    sample_rate: f64,
    midi: u8,
    velocity: u8,
) -> Result<NoteAnalysis, AnalysisError> {
    let onset = detect_onset(signal, sample_rate).ok_or(AnalysisError::NoOnset)?;
    let max_len = (MAX_ANALYSIS_SECS * sample_rate) as usize;
    let trimmed = &signal[onset..(onset + max_len).min(signal.len())];

    let est = estimate_f0_b(trimmed, sample_rate, midi)?;
    let cutoff_hz = (est.f0_hz / 3.0).min(MAX_ENVELOPE_CUTOFF_HZ);

    let mut partials = Vec::with_capacity(est.peaks.len());
    for peak in &est.peaks {
        let env = partial_envelope(trimmed, sample_rate, peak.freq_hz, cutoff_hz);
        let fit_region: Vec<(f64, f64)> = env
            .iter()
            .copied()
            .filter(|&(t, _)| t >= ATTACK_SKIP_SECS)
            .collect();
        if fit_region.is_empty() {
            continue;
        }
        // Peak-hold bridges unison-beat nulls so the fit sees the decay
        // trend, not the interference pattern.
        let held = peak_hold(&fit_region, PEAK_HOLD_SECS);
        let floor_db = tail_median_db(&held);
        let kept: Vec<(f64, f64)> = held
            .iter()
            .copied()
            .filter(|&(_, y)| y > floor_db + decay_fit::NOISE_FLOOR_MARGIN_DB)
            .collect();
        let Ok(fit) = decay_fit::fit_decay_soft(&kept) else {
            continue; // partial too weak to fit; skip, don't fail the note
        };
        partials.push(PartialTrack {
            index: peak.index,
            freq_hz: peak.freq_hz,
            cents_dev: 1200.0 * (peak.freq_hz / (peak.index as f64 * est.f0_hz)).log2(),
            initial_db: fit_region[0].1, // re-referenced below
            t60_prompt: fit.t60_prompt().min(T60_CLAMP_SECS),
            t60_after: fit.t60_after(),
            knee_secs: fit.knee_secs(),
            dual_weight: fit.dual_weight,
        });
    }

    // Re-reference initial levels to the strongest partial = 0 dB.
    let max_db = partials
        .iter()
        .map(|p| p.initial_db)
        .fold(f64::MIN, f64::max);
    for p in &mut partials {
        p.initial_db -= max_db;
    }

    Ok(NoteAnalysis {
        midi,
        velocity,
        f0_hz: est.f0_hz,
        b_coefficient: est.b_coefficient,
        partials,
        attack_bands_db: attack_bands_db(trimmed, sample_rate),
    })
}

/// Per-term clamp inside the distance: one wildly-off partial (e.g. a
/// clamped T60) must rank the candidate badly but not erase the gradient
/// information carried by every other partial.
const DISTANCE_TERM_CLAMP: f64 = 10.0;

/// Fixed penalty for a partial present on one side only (design §5.1).
const MISSING_PARTIAL_PENALTY: f64 = 1.0;

/// Fixed penalty when exactly one side has a dual-decay knee (design §5.1).
const KNEE_MISMATCH_PENALTY: f64 = 1.0;

/// Normalizers that bring each loss term to roughly unit scale
/// (calibration design §5.1): 10 cents, 6 dB.
const CENTS_SCALE: f64 = 10.0;
const DB_SCALE: f64 = 6.0;

/// Loss-term weights for `partial_distance` (calibration design §5.1).
#[derive(Debug, Clone, Copy)]
pub struct PartialWeights {
    /// Partial frequency deviation term (spectral losses are pitch-blind,
    /// Turian & Henry 2020 — this term must exist independently).
    pub w_f: f64,
    /// Decay (T60) term.
    pub w_t: f64,
    /// Initial amplitude distribution term.
    pub w_a: f64,
    /// Dual-decay knee term.
    pub w_k: f64,
    /// Attack band term.
    pub w_b: f64,
}

impl Default for PartialWeights {
    fn default() -> Self {
        Self {
            w_f: 2.0,
            w_t: 2.0,
            w_a: 1.0,
            w_k: 1.0,
            w_b: 1.0,
        }
    }
}

/// Weighted feature distance between two note analyses — the main loss of
/// the calibration loop (calibration design §5.1, minus the perceptual
/// term which lives in phys-calib).
///
/// Partials are paired by index; unpaired partials incur a fixed penalty.
/// Every per-partial term is clamped so a single pathological partial
/// cannot drown out the rest.
pub fn partial_distance(reference: &NoteAnalysis, test: &NoteAnalysis, w: &PartialWeights) -> f64 {
    let clamp = |x: f64| x.min(DISTANCE_TERM_CLAMP);

    let mut freq_term = 0.0;
    let mut t60_term = 0.0;
    let mut amp_term = 0.0;
    let mut knee_term = 0.0;
    let mut paired = 0usize;

    for r in &reference.partials {
        let Some(t) = test.partials.iter().find(|t| t.index == r.index) else {
            continue;
        };
        paired += 1;
        freq_term += clamp((t.cents_dev - r.cents_dev).abs() / CENTS_SCALE);
        t60_term += clamp((t.t60_prompt / r.t60_prompt).ln().abs());
        amp_term += clamp((t.initial_db - r.initial_db).abs() / DB_SCALE);
        // Continuous dual-decay term: weight mismatch replaces the old
        // hard presence/absence penalty, and knee/aftersound differences
        // count in proportion to how much BOTH sides believe in the knee.
        let (wr, wt) = (r.dual_weight, t.dual_weight);
        knee_term += clamp((wr - wt).abs() * KNEE_MISMATCH_PENALTY);
        let both = wr.min(wt);
        if both > 0.0 {
            if let (Some(rk), Some(tk)) = (r.knee_secs, t.knee_secs) {
                knee_term += clamp(both * (tk / rk).ln().abs());
            }
            if let (Some(ra), Some(ta)) = (r.t60_after, t.t60_after) {
                knee_term += clamp(both * (ta / ra).ln().abs());
            }
        }
    }

    let n_ref = reference.partials.len();
    let n_test = test.partials.len();
    let missing = (n_ref - paired) + (n_test - paired);
    let missing_term = if n_ref > 0 {
        missing as f64 * MISSING_PARTIAL_PENALTY / n_ref as f64
    } else {
        0.0
    };

    let mean = |sum: f64| if paired > 0 { sum / paired as f64 } else { 0.0 };

    let bands = reference
        .attack_bands_db
        .len()
        .min(test.attack_bands_db.len());
    let attack_term = if bands > 0 {
        (0..bands)
            .map(|i| {
                clamp((test.attack_bands_db[i] - reference.attack_bands_db[i]).abs() / DB_SCALE)
            })
            .sum::<f64>()
            / bands as f64
    } else {
        0.0
    };

    w.w_f * mean(freq_term)
        + w.w_t * mean(t60_term)
        + w.w_a * mean(amp_term)
        + w.w_k * mean(knee_term)
        + w.w_b * attack_term
        + missing_term
}

/// Window for beat-bridging peak-hold before decay fitting: wide enough to
/// span the null of a slow unison beat, narrow relative to piano T60s so
/// the decay trend is preserved.
const PEAK_HOLD_SECS: f64 = 0.7;

/// Trailing-maximum envelope: each point becomes the maximum level over
/// the previous `window_secs`. Bridges the periodic nulls that unison
/// beating carves into a partial's envelope, so decay fitting sees the
/// underlying energy trend instead of the interference pattern.
/// Points earlier than `window_secs` after the region start are dropped:
/// an unfilled window would hold the region's initial maximum flat,
/// fabricating a plateau that model selection reads as a fake knee.
/// The surviving curve is the true decay delayed by ≤ `window_secs`
/// (consistent across reference and synthesized analyses).
pub fn peak_hold(env: &[(f64, f64)], window_secs: f64) -> Vec<(f64, f64)> {
    let Some(&(t_first, _)) = env.first() else {
        return Vec::new();
    };
    // Monotonic deque of indices with decreasing level.
    let mut deque: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
    let mut out = Vec::with_capacity(env.len());
    for (i, &(t, level)) in env.iter().enumerate() {
        while deque.back().is_some_and(|&j| env[j].1 <= level) {
            deque.pop_back();
        }
        deque.push_back(i);
        while deque.front().is_some_and(|&j| env[j].0 < t - window_secs) {
            deque.pop_front();
        }
        if t - t_first >= window_secs {
            out.push((t, env[deque[0]].1));
        }
    }
    out
}

/// Median level of the trailing fraction of an envelope — the noise floor
/// estimate for `fit_decay_with_floor`.
fn tail_median_db(env: &[(f64, f64)]) -> f64 {
    let tail_len = ((env.len() as f64 * FLOOR_ESTIMATE_TAIL_FRACTION) as usize).max(1);
    let mut tail: Vec<f64> = env[env.len() - tail_len..]
        .iter()
        .map(|&(_, y)| y)
        .collect();
    tail.sort_by(f64::total_cmp);
    tail[tail.len() / 2]
}

/// Butterworth 4th-order = 2 cascaded biquads with these Q values
/// (poles at ±22.5° and ±67.5° on the unit circle).
const BUTTERWORTH4_Q: [f64; 2] = [0.541_196_100_146_197, 1.306_562_964_876_377];

/// Amplitude envelope of one partial via complex demodulation
/// (heterodyne, design §5.3): multiply by e^(−j2πft) to shift the partial
/// to DC, low-pass, take magnitude. Zero-phase (forward-backward)
/// filtering so the envelope is not delayed. Returns `(time_secs,
/// level_db)` at ~1 kHz, ready for `decay_fit`.
///
/// `cutoff_hz` must be below half the spacing to the nearest neighbouring
/// partial (caller uses min(f0/3, 50 Hz), design §5.3).
pub fn partial_envelope(
    signal: &[f64],
    sample_rate: f64,
    freq_hz: f64,
    cutoff_hz: f64,
) -> Vec<(f64, f64)> {
    let omega = 2.0 * std::f64::consts::PI * freq_hz / sample_rate;
    let mut re: Vec<f64> = (0..signal.len())
        .map(|i| signal[i] * (omega * i as f64).cos())
        .collect();
    let mut im: Vec<f64> = (0..signal.len())
        .map(|i| signal[i] * -(omega * i as f64).sin())
        .collect();

    for buf in [&mut re, &mut im] {
        filtfilt_lowpass4(buf, sample_rate, cutoff_hz);
    }

    let step = (sample_rate / ENVELOPE_RATE_HZ).max(1.0) as usize;
    (0..signal.len())
        .step_by(step)
        .map(|i| {
            // sin demodulated to DC has magnitude a/2; ×2 recovers a.
            let mag = 2.0 * (re[i] * re[i] + im[i] * im[i]).sqrt();
            (i as f64 / sample_rate, 20.0 * mag.max(1e-300).log10())
        })
        .collect()
}

/// Attack analysis window after onset (design §5.5).
const ATTACK_WINDOW_SECS: f64 = 0.050;

/// Standard 1/3-octave band centres, 100 Hz – 10 kHz (design §5.5).
const THIRD_OCTAVE_CENTERS_HZ: [f64; 21] = [
    100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0,
    2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0, 8000.0, 10000.0,
];

/// 1/3-octave band energies (dB, arbitrary reference) of the first 50 ms
/// after onset — the hammer-contact fingerprint (design §5.5): softer/longer
/// contact reads directly as missing high-band energy.
///
/// `signal` must start at the onset. Shorter signals are zero-padded by the
/// FFT; band edges are fc·2^(±1/6).
pub fn attack_bands_db(signal: &[f64], sample_rate: f64) -> Vec<f64> {
    let seg_len = ((ATTACK_WINDOW_SECS * sample_rate) as usize).min(signal.len());
    let (spec_db, bin_hz) = magnitude_spectrum_db(&signal[..seg_len], sample_rate);

    THIRD_OCTAVE_CENTERS_HZ
        .iter()
        .map(|&fc| {
            let lo = ((fc * (-1.0_f64 / 6.0).exp2() / bin_hz).round() as usize).max(1);
            let hi =
                ((fc * (1.0_f64 / 6.0).exp2() / bin_hz).round() as usize).min(spec_db.len() - 1);
            let power: f64 = (lo..=hi).map(|k| 10.0_f64.powf(spec_db[k] / 10.0)).sum();
            10.0 * power.max(1e-300).log10()
        })
        .collect()
}

/// One RBJ low-pass biquad (Audio EQ Cookbook), Direct Form 1.
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Biquad {
    fn lowpass(sample_rate: f64, cutoff_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * std::f64::consts::PI * cutoff_hz / sample_rate;
        let alpha = w0.sin() / (2.0 * q);
        let cos_w0 = w0.cos();
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 - cos_w0) / 2.0 / a0,
            b1: (1.0 - cos_w0) / a0,
            b2: (1.0 - cos_w0) / 2.0 / a0,
            a1: -2.0 * cos_w0 / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    fn process_buffer(&self, buf: &mut [f64]) {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for s in buf.iter_mut() {
            let x0 = *s;
            let y0 = self.b0 * x0 + self.b1 * x1 + self.b2 * x2 - self.a1 * y1 - self.a2 * y2;
            x2 = x1;
            x1 = x0;
            y2 = y1;
            y1 = y0;
            *s = y0;
        }
    }
}

/// Zero-phase 4th-order Butterworth low-pass: filter forward, then
/// backward, so phase delays cancel (offline only — non-causal).
fn filtfilt_lowpass4(buf: &mut [f64], sample_rate: f64, cutoff_hz: f64) {
    let stages = [
        Biquad::lowpass(sample_rate, cutoff_hz, BUTTERWORTH4_Q[0]),
        Biquad::lowpass(sample_rate, cutoff_hz, BUTTERWORTH4_Q[1]),
    ];
    for stage in &stages {
        stage.process_buffer(buf);
    }
    buf.reverse();
    for stage in &stages {
        stage.process_buffer(buf);
    }
    buf.reverse();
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
    fn peak_hold_rides_beat_tops() {
        // Unison beating carves deep periodic nulls into a partial's
        // envelope (sum of detuned strings). Peak-hold bridges nulls
        // narrower than its window, recovering the decay trend; beats
        // slower than the window are only attenuated, not removed.
        let t60 = 2.0;
        let slope = -60.0 / t60;
        let env: Vec<(f64, f64)> = (0..4000)
            .map(|i| {
                let t = i as f64 / 1000.0;
                // 2 Hz beat: |cos| nulls every 0.25 s (≪ 0.7 s window),
                // ~40 dB deep.
                let beat_db = 20.0
                    * (2.0 * std::f64::consts::PI * 2.0 * t)
                        .cos()
                        .abs()
                        .max(1e-2)
                        .log10();
                (t, slope * t + beat_db)
            })
            .collect();

        let raw_fit = crate::decay_fit::fit_single(&env).unwrap();
        let held = peak_hold(&env, 0.7);
        let held_fit = crate::decay_fit::fit_single(&held).unwrap();

        // Symmetric ripple leaves the least-squares slope unbiased, so the
        // T60 accuracy claim holds for the peak-held curve; the value of
        // peak-hold is killing the ripple RESIDUAL, which otherwise feeds
        // BIC model selection garbage.
        let held_err = (held_fit.t60() - t60).abs() / t60;
        assert!(held_err < 0.05, "peak-held T60 err {held_err}");
        assert!(
            held_fit.rss < raw_fit.rss / 10.0,
            "peak-hold must remove ripple residual: held rss {} vs raw {}",
            held_fit.rss,
            raw_fit.rss
        );
    }

    #[test]
    fn heterodyne_separates_neighbouring_partials() {
        // Two decaying sines 100 Hz apart; each envelope must yield its own
        // T60 within 5% (spec M1.3), unpolluted by the neighbour.
        let t60_a = 2.0;
        let t60_b = 0.8;
        // amplitude e^(-t/τ) ⇔ T60 = τ·ln(10⁶)/2 ≈ 6.9078·τ
        let tau = |t60: f64| t60 / 6.907_755_278_982_137;
        let n = (3.0 * SR) as usize;
        let signal: Vec<f64> = (0..n)
            .map(|i| {
                let t = i as f64 / SR;
                (2.0 * std::f64::consts::PI * 440.0 * t).sin() * (-t / tau(t60_a)).exp()
                    + (2.0 * std::f64::consts::PI * 540.0 * t).sin() * (-t / tau(t60_b)).exp()
            })
            .collect();

        for (freq, t60_want) in [(440.0, t60_a), (540.0, t60_b)] {
            let env = partial_envelope(&signal, SR, freq, 30.0);
            // Trim filter edge transients and the tail near the other
            // partial's noise floor before fitting.
            let fit_region: Vec<(f64, f64)> = env
                .iter()
                .copied()
                .filter(|&(t, _)| t > 0.1 && t < 2.0)
                .collect();
            let fit = crate::decay_fit::fit_single(&fit_region).unwrap();
            assert!(
                (fit.t60() - t60_want).abs() / t60_want < 0.05,
                "T60 at {freq} Hz: got {}, want {t60_want}",
                fit.t60()
            );
        }
    }

    #[test]
    fn attack_bands_preserve_level_differences() {
        // Two tones at band centres, 20 dB apart: the corresponding
        // 1/3-octave bands must report that difference within 1 dB (spec
        // M1.4), and all 21 bands must be present.
        let n = (0.050 * SR) as usize;
        let signal: Vec<f64> = (0..n)
            .map(|i| {
                let t = i as f64 / SR;
                (2.0 * std::f64::consts::PI * 250.0 * t).sin()
                    + 0.1 * (2.0 * std::f64::consts::PI * 2500.0 * t).sin()
            })
            .collect();
        let bands = attack_bands_db(&signal, SR);
        assert_eq!(bands.len(), 21);
        let idx_250 = 4; // 100,125,160,200,250,…
        let idx_2500 = 14;
        let diff = bands[idx_250] - bands[idx_2500];
        assert!(
            (diff - 20.0).abs() < 1.0,
            "band level difference: got {diff} dB, want 20 ±1 dB"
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

    #[test]
    fn analyze_note_end_to_end_on_synthetic_note() {
        // Spec (design §7): > 10 partials, all fields finite, and the
        // known ground truth recovered: f0 ±1 cent, B ±5%, uniform
        // τ = 0.8 s decay ⇒ T60 ≈ 5.526 s ±10% on every reported partial.
        let mut signal = vec![0.0; (0.1 * SR) as usize];
        signal.extend(stiff_string_signal(440.0, 0.0012, 20, 3.0));
        let analysis = analyze_note(&signal, SR, 69, 80).unwrap();

        assert_eq!(analysis.midi, 69);
        assert_eq!(analysis.velocity, 80);
        assert!(
            analysis.partials.len() > 10,
            "got {} partials",
            analysis.partials.len()
        );
        assert!(cents_between(analysis.f0_hz, 440.0).abs() < 1.0);
        assert!((analysis.b_coefficient - 0.0012).abs() / 0.0012 < 0.05);
        assert_eq!(analysis.attack_bands_db.len(), 21);

        let t60_want = 0.8 * 6.907_755_278_982_137;
        for p in &analysis.partials {
            assert!(p.freq_hz.is_finite() && p.initial_db.is_finite());
            assert!(p.cents_dev.is_finite());
            assert!(
                (p.t60_prompt - t60_want).abs() / t60_want < 0.10,
                "partial {} T60: got {}, want {t60_want} ±10%",
                p.index,
                p.t60_prompt
            );
        }
        // Strongest partial defines the 0 dB reference.
        let max_db = analysis
            .partials
            .iter()
            .map(|p| p.initial_db)
            .fold(f64::MIN, f64::max);
        assert!(max_db.abs() < 1e-9, "reference partial at {max_db} dB");
    }

    #[test]
    fn note_analysis_json_roundtrip() {
        let mut signal = vec![0.0; (0.1 * SR) as usize];
        signal.extend(stiff_string_signal(440.0, 0.0012, 20, 3.0));
        let analysis = analyze_note(&signal, SR, 69, 80).unwrap();
        let json = serde_json::to_string(&analysis).unwrap();
        let back: NoteAnalysis = serde_json::from_str(&json).unwrap();
        assert_eq!(analysis, back);
    }

    #[test]
    fn analyze_note_on_silence_is_no_onset() {
        let signal = vec![0.0; 44_100];
        assert!(matches!(
            analyze_note(&signal, SR, 60, 80),
            Err(AnalysisError::NoOnset)
        ));
    }

    /// Hand-built analysis for distance tests — no signal processing.
    fn synthetic_analysis() -> NoteAnalysis {
        NoteAnalysis {
            midi: 60,
            velocity: 80,
            f0_hz: 261.6,
            b_coefficient: 0.0008,
            partials: (1..=10)
                .map(|n| PartialTrack {
                    index: n,
                    freq_hz: n as f64 * 261.6,
                    cents_dev: 0.5 * (n * n) as f64 / 10.0,
                    initial_db: -(n as f64),
                    t60_prompt: 4.0 / n as f64,
                    t60_after: (n <= 3).then(|| 12.0 / n as f64),
                    knee_secs: (n <= 3).then_some(0.8),
                    dual_weight: if n <= 3 { 0.9 } else { 0.0 },
                })
                .collect(),
            attack_bands_db: (0..21).map(|i| -(i as f64)).collect(),
        }
    }

    #[test]
    fn distance_of_identical_analyses_is_zero() {
        let a = synthetic_analysis();
        assert_eq!(partial_distance(&a, &a, &PartialWeights::default()), 0.0);
    }

    #[test]
    fn distance_grows_monotonically_with_perturbation() {
        let reference = synthetic_analysis();
        let w = PartialWeights::default();
        let perturbed = |cents: f64, t60_factor: f64| {
            let mut t = synthetic_analysis();
            for p in &mut t.partials {
                p.cents_dev += cents;
                p.t60_prompt *= t60_factor;
            }
            partial_distance(&reference, &t, &w)
        };
        let small = perturbed(2.0, 1.1);
        let large = perturbed(6.0, 1.5);
        assert!(small > 0.0);
        assert!(large > small, "large {large} <= small {small}");
    }

    #[test]
    fn missing_partials_are_penalized() {
        let reference = synthetic_analysis();
        let mut test = synthetic_analysis();
        test.partials.truncate(6);
        let d = partial_distance(&reference, &test, &PartialWeights::default());
        assert!(d > 0.0, "missing partials must cost, got {d}");
    }

    #[test]
    fn knee_presence_mismatch_is_penalized() {
        let reference = synthetic_analysis();
        let mut test = synthetic_analysis();
        for p in &mut test.partials {
            p.t60_after = None;
            p.knee_secs = None;
            p.dual_weight = 0.0;
        }
        let d = partial_distance(&reference, &test, &PartialWeights::default());
        assert!(d > 0.0, "knee mismatch must cost, got {d}");
    }
}
