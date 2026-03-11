//! Log-Spectral Distance (LSD) for audio quality measurement.
//!
//! LSD measures the average difference between two power spectra in
//! the log domain. It is widely used for evaluating speech and music
//! synthesis quality.
//!
//! Formula (per frame):
//!   LSD = sqrt(1/K * Σ (10·log₁₀(S_ref(k)) - 10·log₁₀(S_test(k)))²)
//!
//! Where K is the number of frequency bins, S_ref and S_test are
//! power spectra.
//!
//! Interpretation:
//! - < 1.0 dB: excellent match (nearly indistinguishable)
//! - 1.0–2.0 dB: good match (minor differences)
//! - 2.0–3.0 dB: fair (audible differences)
//! - > 3.0 dB: poor (clearly different)
//!
//! Reference: Gray & Markel 1976, "Distance measures for speech processing"

use crate::stft::Spectrogram;

/// Small floor value to avoid log(0).
const POWER_FLOOR: f64 = 1e-10;

/// LSD result for a pair of spectrograms.
#[derive(Debug, Clone)]
pub struct LsdResult {
    /// Per-frame LSD values in dB.
    pub per_frame: Vec<f64>,
    /// Mean LSD across all frames in dB.
    pub mean: f64,
    /// Median LSD across all frames in dB.
    pub median: f64,
    /// Maximum LSD across all frames in dB.
    pub max: f64,
}

/// Compute LSD between two power spectra (single frame).
///
/// Both slices must have the same length. Values should be power
/// spectral density (magnitude²), not magnitude.
pub fn lsd_frame(ref_power: &[f64], test_power: &[f64]) -> f64 {
    assert_eq!(
        ref_power.len(),
        test_power.len(),
        "power spectra must have same length"
    );
    let k = ref_power.len() as f64;
    if k < 1.0 {
        return 0.0;
    }

    let sum_sq: f64 = ref_power
        .iter()
        .zip(test_power.iter())
        .map(|(&r, &t)| {
            let log_r = 10.0 * (r.max(POWER_FLOOR)).log10();
            let log_t = 10.0 * (t.max(POWER_FLOOR)).log10();
            let diff = log_r - log_t;
            diff * diff
        })
        .sum();

    (sum_sq / k).sqrt()
}

/// Compute LSD between two spectrograms frame by frame.
///
/// Both spectrograms must have the same number of frequency bins.
/// If they have different numbers of frames, the shorter one is used.
pub fn lsd(ref_spec: &Spectrogram, test_spec: &Spectrogram) -> LsdResult {
    let num_frames = ref_spec.num_frames.min(test_spec.num_frames);
    assert!(num_frames > 0, "spectrograms must have at least one frame");

    let per_frame: Vec<f64> = (0..num_frames)
        .map(|i| lsd_frame(&ref_spec.power[i], &test_spec.power[i]))
        .collect();

    let mean = per_frame.iter().sum::<f64>() / per_frame.len() as f64;
    let max = per_frame
        .iter()
        .cloned()
        .fold(f64::NEG_INFINITY, f64::max);

    let mut sorted = per_frame.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = if sorted.len() % 2 == 0 {
        (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]) / 2.0
    } else {
        sorted[sorted.len() / 2]
    };

    LsdResult {
        per_frame,
        mean,
        median,
        max,
    }
}

/// Compute LSD directly from raw power spectra (without Spectrogram wrapper).
///
/// Each inner Vec is one frame of power spectral density.
pub fn lsd_from_power(ref_power: &[Vec<f64>], test_power: &[Vec<f64>]) -> LsdResult {
    let num_frames = ref_power.len().min(test_power.len());
    assert!(num_frames > 0, "must have at least one frame");

    let per_frame: Vec<f64> = (0..num_frames)
        .map(|i| lsd_frame(&ref_power[i], &test_power[i]))
        .collect();

    let mean = per_frame.iter().sum::<f64>() / per_frame.len() as f64;
    let max = per_frame
        .iter()
        .cloned()
        .fold(f64::NEG_INFINITY, f64::max);

    let mut sorted = per_frame.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = if sorted.len() % 2 == 0 {
        (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]) / 2.0
    } else {
        sorted[sorted.len() / 2]
    };

    LsdResult {
        per_frame,
        mean,
        median,
        max,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identical_spectra_zero_lsd() {
        let power = vec![0.1, 0.5, 1.0, 0.3, 0.01];
        let lsd = lsd_frame(&power, &power);
        assert!(lsd < 1e-10, "identical spectra should have LSD ≈ 0, got {lsd}");
    }

    #[test]
    fn test_different_spectra_positive_lsd() {
        let ref_power = vec![1.0, 1.0, 1.0, 1.0];
        let test_power = vec![0.1, 0.1, 0.1, 0.1]; // 10x less power = 10dB
        let lsd = lsd_frame(&ref_power, &test_power);
        // Expected: 10*log10(1.0/0.1) = 10 dB per bin → LSD = 10 dB
        assert!(
            (lsd - 10.0).abs() < 0.1,
            "expected ~10 dB LSD, got {lsd}"
        );
    }

    #[test]
    fn test_lsd_symmetric() {
        let a = vec![1.0, 2.0, 0.5];
        let b = vec![0.5, 1.0, 2.0];
        let lsd_ab = lsd_frame(&a, &b);
        let lsd_ba = lsd_frame(&b, &a);
        assert!(
            (lsd_ab - lsd_ba).abs() < 1e-10,
            "LSD should be symmetric: {lsd_ab} vs {lsd_ba}"
        );
    }

    #[test]
    fn test_lsd_from_power() {
        let ref_p = vec![vec![1.0, 1.0], vec![1.0, 1.0]];
        let test_p = vec![vec![1.0, 1.0], vec![0.1, 0.1]];
        let result = lsd_from_power(&ref_p, &test_p);
        assert_eq!(result.per_frame.len(), 2);
        assert!(result.per_frame[0] < 0.01); // identical frame
        assert!(result.per_frame[1] > 5.0); // different frame
        assert!(result.mean > 0.0);
    }
}
