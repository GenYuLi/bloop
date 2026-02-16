use rustfft::{num_complex::Complex, FftPlanner};

/// Result of an FFT analysis.
pub struct SpectrumResult {
    /// Magnitude spectrum (linear scale), one value per frequency bin.
    pub magnitudes: Vec<f32>,
    /// Frequency of each bin in Hz.
    pub frequencies: Vec<f32>,
    /// Phase spectrum in radians.
    pub phases: Vec<f32>,
    /// The sample rate used for analysis.
    pub sample_rate: f32,
    /// FFT size used.
    pub fft_size: usize,
}

impl SpectrumResult {
    /// Find the peak frequency and its magnitude.
    pub fn peak(&self) -> (f32, f32) {
        let (idx, &mag) = self
            .magnitudes
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap())
            .unwrap_or((0, &0.0));
        (self.frequencies[idx], mag)
    }

    /// Convert magnitudes to dB scale (relative to max).
    pub fn magnitudes_db(&self) -> Vec<f32> {
        let max = self
            .magnitudes
            .iter()
            .cloned()
            .fold(0.0f32, f32::max)
            .max(1e-10);
        self.magnitudes
            .iter()
            .map(|&m| 20.0 * (m / max).max(1e-10).log10())
            .collect()
    }

    /// Export spectrum to CSV format.
    pub fn to_csv(&self) -> String {
        let mut csv = String::from("frequency_hz,magnitude,magnitude_db,phase_rad\n");
        let db = self.magnitudes_db();
        for i in 0..self.magnitudes.len() {
            csv.push_str(&format!(
                "{:.2},{:.6},{:.2},{:.4}\n",
                self.frequencies[i], self.magnitudes[i], db[i], self.phases[i]
            ));
        }
        csv
    }
}

/// Perform FFT on a signal and return the frequency spectrum.
///
/// - `samples`: mono f32 PCM signal
/// - `sample_rate`: in Hz
/// - `fft_size`: number of samples per FFT window (must be power of 2 for efficiency)
///
/// Returns only the positive frequencies (up to Nyquist).
pub fn fft(samples: &[f32], sample_rate: f32, fft_size: usize) -> SpectrumResult {
    let n = fft_size.min(samples.len());

    // Apply Hann window to reduce spectral leakage
    let mut buffer: Vec<Complex<f32>> = (0..n)
        .map(|i| {
            let window =
                0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (n - 1) as f32).cos());
            let sample = if i < samples.len() {
                samples[i]
            } else {
                0.0
            };
            Complex::new(sample * window, 0.0)
        })
        .collect();

    // Zero-pad to fft_size if needed
    buffer.resize(fft_size, Complex::new(0.0, 0.0));

    let mut planner = FftPlanner::new();
    let fft_algo = planner.plan_fft_forward(fft_size);
    fft_algo.process(&mut buffer);

    // Only positive frequencies (up to Nyquist)
    let num_bins = fft_size / 2 + 1;
    let freq_resolution = sample_rate / fft_size as f32;

    let mut magnitudes = Vec::with_capacity(num_bins);
    let mut frequencies = Vec::with_capacity(num_bins);
    let mut phases = Vec::with_capacity(num_bins);

    for i in 0..num_bins {
        let mag = buffer[i].norm() / (n as f32 / 2.0); // Normalize
        let phase = buffer[i].arg();
        magnitudes.push(mag);
        frequencies.push(i as f32 * freq_resolution);
        phases.push(phase);
    }

    SpectrumResult {
        magnitudes,
        frequencies,
        phases,
        sample_rate,
        fft_size,
    }
}

/// Short-Time Fourier Transform (STFT) — spectrogram.
///
/// Returns a series of SpectrumResults, one per time window.
/// Useful for visualizing how the frequency content changes over time.
pub fn stft(
    samples: &[f32],
    sample_rate: f32,
    window_size: usize,
    hop_size: usize,
) -> Vec<SpectrumResult> {
    let mut results = Vec::new();
    let mut pos = 0;

    while pos + window_size <= samples.len() {
        let window = &samples[pos..pos + window_size];
        results.push(fft(window, sample_rate, window_size));
        pos += hop_size;
    }

    results
}

/// Autocorrelation of a signal.
///
/// Useful for pitch detection and periodicity analysis.
/// Returns the autocorrelation function (normalized).
pub fn autocorrelation(samples: &[f32], max_lag: usize) -> Vec<f32> {
    let n = samples.len();
    let max_lag = max_lag.min(n - 1);
    let mut result = Vec::with_capacity(max_lag + 1);

    // Energy at lag 0 (for normalization)
    let energy: f32 = samples.iter().map(|s| s * s).sum();
    if energy < 1e-10 {
        return vec![0.0; max_lag + 1];
    }

    for lag in 0..=max_lag {
        let mut sum = 0.0;
        for i in 0..n - lag {
            sum += samples[i] * samples[i + lag];
        }
        result.push(sum / energy);
    }

    result
}

/// Estimate the fundamental frequency from autocorrelation.
///
/// Returns (frequency_hz, confidence) where confidence is 0.0..1.0.
pub fn estimate_pitch(samples: &[f32], sample_rate: f32) -> (f32, f32) {
    // Search for periods between 50Hz and 4000Hz
    let min_lag = (sample_rate / 4000.0) as usize;
    let max_lag = (sample_rate / 50.0) as usize;

    let ac = autocorrelation(samples, max_lag);

    // Find the highest peak in the autocorrelation after the initial decay
    let mut best_lag = min_lag;
    let mut best_val = 0.0f32;

    for lag in min_lag..=max_lag.min(ac.len() - 1) {
        if ac[lag] > best_val {
            best_val = ac[lag];
            best_lag = lag;
        }
    }

    let freq = sample_rate / best_lag as f32;
    let confidence = best_val.clamp(0.0, 1.0);

    (freq, confidence)
}
