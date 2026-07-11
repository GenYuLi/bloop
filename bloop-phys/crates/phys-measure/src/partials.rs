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

/// RMS window for onset detection (design §5.1).
const ONSET_RMS_WINDOW_SECS: f64 = 0.010;

/// Onset threshold relative to the peak RMS level (design §5.1: peak − 40 dB).
const ONSET_THRESHOLD_DB: f64 = -40.0;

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
}
