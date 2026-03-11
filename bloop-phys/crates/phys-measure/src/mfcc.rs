//! Mel-Frequency Cepstral Coefficients (MFCC) for timbral comparison.
//!
//! MFCCs capture the spectral envelope shape on a perceptual (mel) scale,
//! making them ideal for comparing the "timbre" or "character" of sounds
//! regardless of pitch or loudness.
//!
//! Pipeline: windowed FFT → power spectrum → mel filterbank → log → DCT-II
//!           → first 13 coefficients = MFCC vector
//!
//! Distance: cosine distance between MFCC vectors.
//!   cos_dist = 1 - (a·b) / (|a|·|b|)
//!
//! Interpretation:
//! - cos_dist < 0.05: very similar timbre
//! - cos_dist < 0.15: similar timbre
//! - cos_dist > 0.30: clearly different timbre
//!
//! Reference: Davis & Mermelstein 1980, "Comparison of parametric
//! representations for monosyllabic word recognition"

use std::f64::consts::PI;

use crate::stft::Spectrogram;

/// Number of MFCC coefficients to extract (including c0).
const NUM_MFCC: usize = 13;

/// Number of mel filterbank channels.
const NUM_MEL_FILTERS: usize = 26;

/// Convert frequency in Hz to mel scale.
/// mel = 2595 * log10(1 + f/700)
#[inline]
fn hz_to_mel(hz: f64) -> f64 {
    2595.0 * (1.0 + hz / 700.0).log10()
}

/// Convert mel scale to frequency in Hz.
/// f = 700 * (10^(mel/2595) - 1)
#[inline]
fn mel_to_hz(mel: f64) -> f64 {
    700.0 * (10.0_f64.powf(mel / 2595.0) - 1.0)
}

/// Mel filterbank: triangular filters spaced linearly on the mel scale.
#[derive(Debug, Clone)]
pub struct MelFilterbank {
    /// Filter weights: filters[i] is a Vec of (bin_index, weight) pairs.
    filters: Vec<Vec<(usize, f64)>>,
}

impl MelFilterbank {
    /// Create a mel filterbank.
    ///
    /// - `num_filters`: Number of triangular filters (typically 26)
    /// - `fft_size`: FFT size used (determines number of frequency bins)
    /// - `sample_rate`: Audio sample rate in Hz
    /// - `f_min`: Minimum frequency in Hz (typically 0 or 20)
    /// - `f_max`: Maximum frequency in Hz (typically sample_rate/2)
    pub fn new(
        num_filters: usize,
        fft_size: usize,
        sample_rate: f64,
        f_min: f64,
        f_max: f64,
    ) -> Self {
        let num_bins = fft_size / 2 + 1;
        let mel_min = hz_to_mel(f_min);
        let mel_max = hz_to_mel(f_max);

        // num_filters + 2 equally spaced points on mel scale
        let mel_points: Vec<f64> = (0..=num_filters + 1)
            .map(|i| mel_min + (mel_max - mel_min) * i as f64 / (num_filters + 1) as f64)
            .collect();

        // Convert mel points to FFT bin indices
        let bin_points: Vec<f64> = mel_points
            .iter()
            .map(|&m| mel_to_hz(m) * fft_size as f64 / sample_rate)
            .collect();

        // Build triangular filters
        let mut filters = Vec::with_capacity(num_filters);
        for i in 0..num_filters {
            let left = bin_points[i];
            let center = bin_points[i + 1];
            let right = bin_points[i + 2];

            let mut filter = Vec::new();
            let bin_start = left.floor() as usize;
            let bin_end = (right.ceil() as usize).min(num_bins - 1);

            for bin in bin_start..=bin_end {
                let b = bin as f64;
                let weight = if b < left || b > right {
                    0.0
                } else if b <= center {
                    if (center - left).abs() < 1e-10 {
                        1.0
                    } else {
                        (b - left) / (center - left)
                    }
                } else if (right - center).abs() < 1e-10 {
                    1.0
                } else {
                    (right - b) / (right - center)
                };

                if weight > 1e-8 {
                    filter.push((bin, weight));
                }
            }
            filters.push(filter);
        }

        Self { filters }
    }

    /// Apply filterbank to a power spectrum, returning mel energies.
    pub fn apply(&self, power_spectrum: &[f64]) -> Vec<f64> {
        self.filters
            .iter()
            .map(|filter| {
                filter
                    .iter()
                    .map(|&(bin, weight)| {
                        if bin < power_spectrum.len() {
                            power_spectrum[bin] * weight
                        } else {
                            0.0
                        }
                    })
                    .sum::<f64>()
                    .max(1e-10) // floor to avoid log(0)
            })
            .collect()
    }
}

/// DCT-II: convert log mel energies to cepstral coefficients.
///
/// c[k] = Σ_n log_mel[n] * cos(π*k*(2n+1) / (2N))
fn dct_ii(log_mel: &[f64], num_coeffs: usize) -> Vec<f64> {
    let n = log_mel.len() as f64;
    (0..num_coeffs)
        .map(|k| {
            log_mel
                .iter()
                .enumerate()
                .map(|(i, &val)| val * (PI * k as f64 * (2.0 * i as f64 + 1.0) / (2.0 * n)).cos())
                .sum::<f64>()
        })
        .collect()
}

/// Compute MFCCs for a single frame's power spectrum.
pub fn mfcc_frame(
    power_spectrum: &[f64],
    filterbank: &MelFilterbank,
    num_coeffs: usize,
) -> Vec<f64> {
    let mel_energies = filterbank.apply(power_spectrum);
    let log_mel: Vec<f64> = mel_energies.iter().map(|&e| e.ln()).collect();
    dct_ii(&log_mel, num_coeffs)
}

/// MFCC extraction result.
#[derive(Debug, Clone)]
pub struct MfccResult {
    /// MFCC coefficients per frame: shape [num_frames][num_coeffs].
    pub coefficients: Vec<Vec<f64>>,
    /// Mean MFCC vector across all frames.
    pub mean: Vec<f64>,
}

/// Extract MFCCs from a spectrogram.
///
/// - `spectrogram`: Power spectrogram (from STFT)
/// - `sample_rate`: Audio sample rate
/// - `num_coeffs`: Number of cepstral coefficients (default 13)
pub fn mfcc(spectrogram: &Spectrogram, sample_rate: f64, num_coeffs: usize) -> MfccResult {
    let fft_size = spectrogram.fft_size;
    let filterbank = MelFilterbank::new(
        NUM_MEL_FILTERS,
        fft_size,
        sample_rate,
        0.0,
        sample_rate / 2.0,
    );

    let coefficients: Vec<Vec<f64>> = spectrogram
        .power
        .iter()
        .map(|frame| mfcc_frame(frame, &filterbank, num_coeffs))
        .collect();

    let num_frames = coefficients.len();
    let mean = if num_frames > 0 {
        let mut avg = vec![0.0; num_coeffs];
        for frame in &coefficients {
            for (i, &c) in frame.iter().enumerate() {
                avg[i] += c;
            }
        }
        for v in &mut avg {
            *v /= num_frames as f64;
        }
        avg
    } else {
        vec![0.0; num_coeffs]
    };

    MfccResult {
        coefficients,
        mean,
    }
}

/// Extract MFCCs directly from power spectra frames.
pub fn mfcc_from_power(
    power_frames: &[Vec<f64>],
    fft_size: usize,
    sample_rate: f64,
    num_coeffs: usize,
) -> MfccResult {
    let filterbank = MelFilterbank::new(
        NUM_MEL_FILTERS,
        fft_size,
        sample_rate,
        0.0,
        sample_rate / 2.0,
    );

    let coefficients: Vec<Vec<f64>> = power_frames
        .iter()
        .map(|frame| mfcc_frame(frame, &filterbank, num_coeffs))
        .collect();

    let num_frames = coefficients.len();
    let mean = if num_frames > 0 {
        let mut avg = vec![0.0; num_coeffs];
        for frame in &coefficients {
            for (i, &c) in frame.iter().enumerate() {
                avg[i] += c;
            }
        }
        for v in &mut avg {
            *v /= num_frames as f64;
        }
        avg
    } else {
        vec![0.0; num_coeffs]
    };

    MfccResult {
        coefficients,
        mean,
    }
}

/// Cosine distance between two vectors.
///
/// cos_dist = 1 - (a·b) / (|a|·|b|)
///
/// Returns 0 for identical vectors, 1 for orthogonal, 2 for opposite.
pub fn cosine_distance(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len(), "vectors must have same length");
    let dot: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let norm_b: f64 = b.iter().map(|x| x * x).sum::<f64>().sqrt();

    if norm_a < 1e-10 || norm_b < 1e-10 {
        return 1.0; // treat zero vectors as maximally different
    }

    1.0 - dot / (norm_a * norm_b)
}

/// Compute MFCC cosine distance between two spectrograms.
///
/// Extracts MFCCs from both, computes mean vectors, returns cosine distance.
pub fn mfcc_distance(
    ref_spec: &Spectrogram,
    test_spec: &Spectrogram,
    sample_rate: f64,
) -> f64 {
    let ref_mfcc = mfcc(ref_spec, sample_rate, NUM_MFCC);
    let test_mfcc = mfcc(test_spec, sample_rate, NUM_MFCC);
    cosine_distance(&ref_mfcc.mean, &test_mfcc.mean)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hz_mel_roundtrip() {
        let freqs = [100.0, 440.0, 1000.0, 4000.0, 8000.0];
        for &f in &freqs {
            let roundtrip = mel_to_hz(hz_to_mel(f));
            assert!(
                (roundtrip - f).abs() < 0.01,
                "roundtrip failed for {f}: got {roundtrip}"
            );
        }
    }

    #[test]
    fn test_cosine_distance_identical() {
        let a = vec![1.0, 2.0, 3.0];
        let dist = cosine_distance(&a, &a);
        assert!(dist < 1e-10, "identical vectors should have dist ≈ 0, got {dist}");
    }

    #[test]
    fn test_cosine_distance_orthogonal() {
        let a = vec![1.0, 0.0];
        let b = vec![0.0, 1.0];
        let dist = cosine_distance(&a, &b);
        assert!(
            (dist - 1.0).abs() < 1e-10,
            "orthogonal vectors should have dist = 1, got {dist}"
        );
    }

    #[test]
    fn test_cosine_distance_opposite() {
        let a = vec![1.0, 2.0, 3.0];
        let b: Vec<f64> = a.iter().map(|x| -x).collect();
        let dist = cosine_distance(&a, &b);
        assert!(
            (dist - 2.0).abs() < 1e-10,
            "opposite vectors should have dist = 2, got {dist}"
        );
    }

    #[test]
    fn test_mel_filterbank_coverage() {
        let fb = MelFilterbank::new(26, 2048, 44100.0, 0.0, 22050.0);
        assert_eq!(fb.filters.len(), 26);
        // Each filter should have at least one non-zero weight
        for (i, filter) in fb.filters.iter().enumerate() {
            assert!(
                !filter.is_empty(),
                "filter {i} has no weights"
            );
        }
    }

    #[test]
    fn test_dct_ii_known_values() {
        // DCT-II of constant signal: only c0 should be non-zero
        let signal = vec![1.0; 8];
        let coeffs = dct_ii(&signal, 4);
        assert!(coeffs[0] > 0.0, "c0 should be positive for constant signal");
        // Higher coefficients should be near zero
        for (i, &c) in coeffs.iter().enumerate().skip(1) {
            assert!(
                c.abs() < 1e-10,
                "c{i} should be ~0 for constant signal, got {c}"
            );
        }
    }

    #[test]
    fn test_mfcc_from_power_basic() {
        // Create a simple flat power spectrum
        let fft_size = 2048;
        let num_bins = fft_size / 2 + 1;
        let flat_power: Vec<f64> = vec![1.0; num_bins];
        let frames = vec![flat_power.clone(), flat_power];

        let result = mfcc_from_power(&frames, fft_size, 44100.0, 13);
        assert_eq!(result.coefficients.len(), 2);
        assert_eq!(result.coefficients[0].len(), 13);
        assert_eq!(result.mean.len(), 13);
    }
}
