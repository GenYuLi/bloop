//! Automated comparison report combining all quality metrics.
//!
//! Produces a structured report comparing synthesized vs reference audio
//! using LSD, MFCC cosine distance, and pass/fail thresholds.
//!
//! Thresholds (from research/notes/06_audio_metrics.md):
//! - LSD < 2.0 dB: pass
//! - MFCC cosine distance < 0.15: pass (cosine similarity > 0.85)

use crate::lsd::{self, LsdResult};
use crate::mfcc::{self, MfccResult};
use crate::stft::{self, StftConfig, WindowType};

/// Default LSD threshold in dB. Below this = pass.
const DEFAULT_LSD_THRESHOLD: f64 = 2.0;

/// Default MFCC cosine distance threshold. Below this = pass.
const DEFAULT_MFCC_THRESHOLD: f64 = 0.15;

/// Quality assessment verdict.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Verdict {
    /// All metrics within thresholds.
    Pass,
    /// Some metrics outside thresholds.
    Fail,
}

/// Thresholds for pass/fail determination.
#[derive(Debug, Clone)]
pub struct Thresholds {
    /// Maximum acceptable LSD in dB.
    pub lsd_max: f64,
    /// Maximum acceptable MFCC cosine distance.
    pub mfcc_cos_max: f64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            lsd_max: DEFAULT_LSD_THRESHOLD,
            mfcc_cos_max: DEFAULT_MFCC_THRESHOLD,
        }
    }
}

/// Complete comparison report.
#[derive(Debug, Clone)]
pub struct ComparisonReport {
    /// LSD analysis result.
    pub lsd: LsdResult,
    /// MFCC analysis result for reference.
    pub ref_mfcc: MfccResult,
    /// MFCC analysis result for test.
    pub test_mfcc: MfccResult,
    /// MFCC cosine distance (mean vectors).
    pub mfcc_cosine_dist: f64,
    /// Overall verdict.
    pub verdict: Verdict,
    /// Thresholds used.
    pub thresholds: Thresholds,
    /// Sample rate used for analysis.
    pub sample_rate: f64,
    /// FFT size used.
    pub fft_size: usize,
}

impl ComparisonReport {
    /// Whether LSD is within threshold.
    pub fn lsd_pass(&self) -> bool {
        self.lsd.mean < self.thresholds.lsd_max
    }

    /// Whether MFCC distance is within threshold.
    pub fn mfcc_pass(&self) -> bool {
        self.mfcc_cosine_dist < self.thresholds.mfcc_cos_max
    }

    /// Format as a human-readable summary.
    pub fn summary(&self) -> String {
        let lsd_status = if self.lsd_pass() { "PASS" } else { "FAIL" };
        let mfcc_status = if self.mfcc_pass() { "PASS" } else { "FAIL" };
        let overall = match self.verdict {
            Verdict::Pass => "PASS",
            Verdict::Fail => "FAIL",
        };

        format!(
            "=== Audio Quality Report ===\n\
             LSD:  {:.2} dB (threshold: {:.1} dB) [{lsd_status}]\n\
             MFCC: {:.4} (threshold: {:.2}) [{mfcc_status}]\n\
             Overall: {overall}",
            self.lsd.mean, self.thresholds.lsd_max,
            self.mfcc_cosine_dist, self.thresholds.mfcc_cos_max,
        )
    }
}

/// Compare two audio signals and produce a quality report.
///
/// - `reference`: Reference audio signal (e.g. real piano recording)
/// - `test`: Test audio signal (e.g. synthesized output)
/// - `sample_rate`: Sample rate of both signals
/// - `thresholds`: Pass/fail thresholds (use `Thresholds::default()` for standard)
pub fn compare(
    reference: &[f64],
    test: &[f64],
    sample_rate: f64,
    thresholds: Thresholds,
) -> ComparisonReport {
    let config = StftConfig {
        fft_size: 2048,
        hop_size: 512,
        window_type: WindowType::Hann,
    };

    compare_with_config(reference, test, sample_rate, &config, thresholds)
}

/// Compare with custom STFT configuration.
pub fn compare_with_config(
    reference: &[f64],
    test: &[f64],
    sample_rate: f64,
    config: &StftConfig,
    thresholds: Thresholds,
) -> ComparisonReport {
    let ref_spec = stft::stft(reference, config);
    let test_spec = stft::stft(test, config);

    let lsd_result = lsd::lsd(&ref_spec, &test_spec);
    let ref_mfcc = mfcc::mfcc(&ref_spec, sample_rate, 13);
    let test_mfcc = mfcc::mfcc(&test_spec, sample_rate, 13);
    let mfcc_dist = mfcc::cosine_distance(&ref_mfcc.mean, &test_mfcc.mean);

    let lsd_ok = lsd_result.mean < thresholds.lsd_max;
    let mfcc_ok = mfcc_dist < thresholds.mfcc_cos_max;
    let verdict = if lsd_ok && mfcc_ok {
        Verdict::Pass
    } else {
        Verdict::Fail
    };

    ComparisonReport {
        lsd: lsd_result,
        ref_mfcc,
        test_mfcc,
        mfcc_cosine_dist: mfcc_dist,
        verdict,
        thresholds,
        sample_rate,
        fft_size: config.fft_size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identical_signals_pass() {
        let sr = 44100.0;
        let signal: Vec<f64> = (0..44100)
            .map(|i| (2.0 * std::f64::consts::PI * 440.0 * i as f64 / sr).sin())
            .collect();

        let report = compare(&signal, &signal, sr, Thresholds::default());
        assert_eq!(report.verdict, Verdict::Pass);
        assert!(report.lsd.mean < 0.01);
        assert!(report.mfcc_cosine_dist < 0.01);
    }

    #[test]
    fn test_different_signals_fail() {
        let sr = 44100.0;
        let sig_a: Vec<f64> = (0..44100)
            .map(|i| (2.0 * std::f64::consts::PI * 440.0 * i as f64 / sr).sin())
            .collect();
        // White noise (pseudo)
        let sig_b: Vec<f64> = (0..44100)
            .map(|i| (i as f64 * 1.618033988).sin())
            .collect();

        let report = compare(&sig_a, &sig_b, sr, Thresholds::default());
        assert_eq!(report.verdict, Verdict::Fail);
    }

    #[test]
    fn test_summary_format() {
        let sr = 44100.0;
        let signal: Vec<f64> = (0..4410)
            .map(|i| (2.0 * std::f64::consts::PI * 440.0 * i as f64 / sr).sin())
            .collect();

        let report = compare(&signal, &signal, sr, Thresholds::default());
        let summary = report.summary();
        assert!(summary.contains("PASS"));
        assert!(summary.contains("LSD"));
        assert!(summary.contains("MFCC"));
    }
}
