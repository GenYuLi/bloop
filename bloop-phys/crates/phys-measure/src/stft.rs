//! Short-Time Fourier Transform utilities.
//!
//! Shared STFT computation used by LSD, MFCC, and multi-resolution loss.
//! All computation in f64. Uses `realfft` for efficient real-valued FFT.

use num_complex::Complex64;
use realfft::RealFftPlanner;

// ─── Window functions ──────────────────────────────────────────────────────

/// Supported window function types for STFT analysis.
#[derive(Clone, Copy, Debug)]
pub enum WindowType {
    /// Hann window: 0.5 * (1 - cos(2π n / (N-1)))
    Hann,
    /// Hamming window: 0.54 - 0.46 * cos(2π n / (N-1))
    Hamming,
}

/// Generate a window function of the given type and size.
///
/// Returns a `Vec<f64>` of length `size` containing the window coefficients.
///
/// # Panics
///
/// Panics if `size` is zero.
pub fn window(window_type: WindowType, size: usize) -> Vec<f64> {
    assert!(size > 0, "window size must be > 0");

    if size == 1 {
        return vec![1.0];
    }

    let n_minus_1 = (size - 1) as f64;

    (0..size)
        .map(|n| {
            let cos_val = (2.0 * std::f64::consts::PI * n as f64 / n_minus_1).cos();
            match window_type {
                WindowType::Hann => 0.5 * (1.0 - cos_val),
                WindowType::Hamming => 0.54 - 0.46 * cos_val,
            }
        })
        .collect()
}

// ─── STFT configuration ────────────────────────────────────────────────────

/// Configuration for STFT computation.
pub struct StftConfig {
    /// FFT size (number of samples per frame). Must be even.
    pub fft_size: usize,
    /// Hop size (number of samples between successive frames).
    pub hop_size: usize,
    /// Window function to apply before FFT.
    pub window_type: WindowType,
}

// ─── Spectrogram ────────────────────────────────────────────────────────────

/// Result of an STFT computation.
///
/// Contains both magnitude and power spectrograms. Each inner `Vec` represents
/// one time frame with `fft_size / 2 + 1` frequency bins (non-negative
/// frequencies only, since the input is real-valued).
pub struct Spectrogram {
    /// Magnitude spectrogram: `|X[k]|` for each frame.
    /// Dimensions: `[num_frames][num_bins]` where `num_bins = fft_size / 2 + 1`.
    pub magnitude: Vec<Vec<f64>>,

    /// Power spectrogram: `|X[k]|²` for each frame.
    /// Same dimensions as `magnitude`.
    pub power: Vec<Vec<f64>>,

    /// FFT size used for the transform.
    pub fft_size: usize,

    /// Hop size used between frames.
    pub hop_size: usize,

    /// Number of time frames in the spectrogram.
    pub num_frames: usize,
}

impl Spectrogram {
    /// Convert a frequency bin index to Hz.
    ///
    /// `freq = bin * sample_rate / fft_size`
    pub fn freq_bin_hz(&self, bin: usize, sample_rate: f64) -> f64 {
        bin as f64 * sample_rate / self.fft_size as f64
    }

    /// Number of frequency bins: `fft_size / 2 + 1`.
    pub fn num_bins(&self) -> usize {
        self.fft_size / 2 + 1
    }
}

// ─── STFT computation ───────────────────────────────────────────────────────

/// Compute the Short-Time Fourier Transform of a real-valued signal.
///
/// For each frame:
/// 1. Extract `fft_size` samples starting at `frame * hop_size`
/// 2. Multiply element-wise by the window function
/// 3. Compute real FFT → `fft_size / 2 + 1` complex coefficients
/// 4. Store magnitude (`|X|`) and power (`|X|²`)
///
/// The signal is zero-padded at the end if the last frame extends beyond it.
pub fn stft(signal: &[f64], config: &StftConfig) -> Spectrogram {
    let fft_size = config.fft_size;
    let hop_size = config.hop_size;
    let num_bins = fft_size / 2 + 1;

    // Compute number of frames: enough to cover the entire signal.
    // A frame starting at position `start` reads samples [start, start + fft_size).
    // We need at least one frame, and we include any frame whose start is within
    // the signal (zero-padding the tail).
    let num_frames = if signal.is_empty() {
        0
    } else {
        // Number of frames = ceil((signal_len) / hop_size), but at least 1
        // if signal is non-empty.
        (signal.len().saturating_sub(1)) / hop_size + 1
    };

    if num_frames == 0 {
        return Spectrogram {
            magnitude: Vec::new(),
            power: Vec::new(),
            fft_size,
            hop_size,
            num_frames: 0,
        };
    }

    // Pre-compute window coefficients.
    let win = window(config.window_type, fft_size);

    // Set up real FFT planner.
    let mut planner = RealFftPlanner::<f64>::new();
    let r2c = planner.plan_fft_forward(fft_size);

    // Scratch buffer for the FFT (realfft may need it).
    let mut scratch = r2c.make_scratch_vec();

    // Reusable buffers.
    let mut frame_buf = r2c.make_input_vec(); // length = fft_size
    let mut spectrum = r2c.make_output_vec(); // length = fft_size / 2 + 1

    let mut magnitude = Vec::with_capacity(num_frames);
    let mut power = Vec::with_capacity(num_frames);

    for frame_idx in 0..num_frames {
        let start = frame_idx * hop_size;

        // Fill frame buffer: copy from signal, zero-pad if necessary.
        for i in 0..fft_size {
            let sample_idx = start + i;
            let sample = if sample_idx < signal.len() {
                signal[sample_idx]
            } else {
                0.0
            };
            frame_buf[i] = sample * win[i];
        }

        // Compute real FFT in-place.
        r2c.process_with_scratch(&mut frame_buf, &mut spectrum, &mut scratch)
            .expect("FFT processing failed");

        // Extract magnitude and power for this frame.
        let mut mag_frame = Vec::with_capacity(num_bins);
        let mut pow_frame = Vec::with_capacity(num_bins);

        for &Complex64 { re, im } in &spectrum {
            let mag = (re * re + im * im).sqrt();
            mag_frame.push(mag);
            pow_frame.push(mag * mag);
        }

        magnitude.push(mag_frame);
        power.push(pow_frame);
    }

    Spectrogram {
        magnitude,
        power,
        fft_size,
        hop_size,
        num_frames,
    }
}

// ─── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    /// Test that `num_bins` returns `fft_size / 2 + 1`.
    #[test]
    fn test_num_bins() {
        let spec = Spectrogram {
            magnitude: Vec::new(),
            power: Vec::new(),
            fft_size: 1024,
            hop_size: 512,
            num_frames: 0,
        };
        assert_eq!(spec.num_bins(), 513);

        let spec2 = Spectrogram {
            magnitude: Vec::new(),
            power: Vec::new(),
            fft_size: 2048,
            hop_size: 512,
            num_frames: 0,
        };
        assert_eq!(spec2.num_bins(), 1025);
    }

    /// Test that window functions sum to expected values.
    ///
    /// - Hann window of size N sums to N/2.
    /// - Hamming window of size N sums to N * 0.54 (approximately, since the
    ///   cosine terms cancel out for symmetric windows).
    #[test]
    fn test_window_sums() {
        let size = 1024;

        let hann_win = window(WindowType::Hann, size);
        assert_eq!(hann_win.len(), size);
        let hann_sum: f64 = hann_win.iter().sum();
        // Hann window sum ≈ N/2
        assert_relative_eq!(hann_sum, size as f64 / 2.0, epsilon = 1.0);

        let hamming_win = window(WindowType::Hamming, size);
        assert_eq!(hamming_win.len(), size);
        let hamming_sum: f64 = hamming_win.iter().sum();
        // Hamming window: DC component is 0.54, so sum ≈ 0.54 * N
        assert_relative_eq!(hamming_sum, 0.54 * size as f64, epsilon = 1.0);
    }

    /// Test that Hann window endpoints are zero and center is 1.0.
    #[test]
    fn test_hann_window_shape() {
        let win = window(WindowType::Hann, 256);
        assert_relative_eq!(win[0], 0.0, epsilon = 1e-12);
        assert_relative_eq!(win[255], 0.0, epsilon = 1e-12);
        assert_relative_eq!(win[127], 1.0, epsilon = 0.01);
    }

    /// Test that a pure sine at 1000 Hz produces a peak at the correct bin (±1 bin).
    #[test]
    fn test_sine_peak_at_correct_bin() {
        let sample_rate = 44100.0;
        let freq = 1000.0;
        let fft_size = 4096;

        // Generate ~1 second of a pure sine wave.
        let num_samples = sample_rate as usize;
        let signal: Vec<f64> = (0..num_samples)
            .map(|n| {
                (2.0 * std::f64::consts::PI * freq * n as f64 / sample_rate).sin()
            })
            .collect();

        let config = StftConfig {
            fft_size,
            hop_size: fft_size, // non-overlapping frames
            window_type: WindowType::Hann,
        };

        let spec = stft(&signal, &config);

        // The expected bin for 1000 Hz:
        // bin = freq * fft_size / sample_rate = 1000 * 4096 / 44100 ≈ 92.88
        let expected_bin = (freq * fft_size as f64 / sample_rate).round() as usize;

        // Check at least one frame was produced.
        assert!(spec.num_frames > 0);
        assert_eq!(spec.num_bins(), fft_size / 2 + 1);

        // Use a middle frame (avoid edge effects from zero-padding).
        let mid_frame = spec.num_frames / 2;
        let frame = &spec.magnitude[mid_frame];

        // Find the bin with maximum magnitude.
        let peak_bin = frame
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap())
            .map(|(idx, _)| idx)
            .unwrap();

        // The peak should be within ±1 bin of the expected bin.
        let bin_diff = (peak_bin as i64 - expected_bin as i64).unsigned_abs();
        assert!(
            bin_diff <= 1,
            "Expected peak near bin {expected_bin}, but found at bin {peak_bin} (diff = {bin_diff})"
        );

        // Also verify freq_bin_hz conversion.
        let peak_freq = spec.freq_bin_hz(peak_bin, sample_rate);
        let freq_error = (peak_freq - freq).abs();
        // With fft_size=4096 at 44100 Hz, bin resolution ≈ 10.77 Hz,
        // so ±1 bin means ±~11 Hz tolerance.
        let bin_resolution = sample_rate / fft_size as f64;
        assert!(
            freq_error < 2.0 * bin_resolution,
            "Expected peak near {freq} Hz, got {peak_freq} Hz (error = {freq_error} Hz)"
        );
    }

    /// Test that power spectrogram values equal magnitude squared.
    #[test]
    fn test_power_equals_magnitude_squared() {
        let sample_rate = 44100.0;
        let signal: Vec<f64> = (0..2048)
            .map(|n| (2.0 * std::f64::consts::PI * 440.0 * n as f64 / sample_rate).sin())
            .collect();

        let config = StftConfig {
            fft_size: 1024,
            hop_size: 512,
            window_type: WindowType::Hamming,
        };

        let spec = stft(&signal, &config);

        for frame_idx in 0..spec.num_frames {
            for bin in 0..spec.num_bins() {
                let mag = spec.magnitude[frame_idx][bin];
                let pow = spec.power[frame_idx][bin];
                assert_relative_eq!(pow, mag * mag, epsilon = 1e-10);
            }
        }
    }

    /// Test that an empty signal produces zero frames.
    #[test]
    fn test_empty_signal() {
        let config = StftConfig {
            fft_size: 1024,
            hop_size: 512,
            window_type: WindowType::Hann,
        };
        let spec = stft(&[], &config);
        assert_eq!(spec.num_frames, 0);
        assert!(spec.magnitude.is_empty());
        assert!(spec.power.is_empty());
    }

    /// Test zero-padding: a signal shorter than fft_size still produces one frame.
    #[test]
    fn test_short_signal_zero_padded() {
        let signal = vec![1.0; 100];
        let config = StftConfig {
            fft_size: 1024,
            hop_size: 512,
            window_type: WindowType::Hann,
        };
        let spec = stft(&signal, &config);
        assert_eq!(spec.num_frames, 1);
        assert_eq!(spec.magnitude[0].len(), 513);
    }
}
