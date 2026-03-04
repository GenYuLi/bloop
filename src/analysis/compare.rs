use crate::analysis::spectrum;

/// Result of comparing two audio signals.
pub struct CompareResult {
    /// RMS loudness of A and B
    pub rms_a: f32,
    pub rms_b: f32,
    /// Peak amplitude of A and B
    pub peak_a: f32,
    pub peak_b: f32,
    /// Spectral centroid (brightness) of A and B in Hz
    pub centroid_a: f32,
    pub centroid_b: f32,
    /// Energy in frequency bands [bass, low_mid, mid, high_mid, treble]
    /// Ranges: 0-200, 200-500, 500-2000, 2000-5000, 5000-20000 Hz
    pub band_energy_a: [f32; 5],
    pub band_energy_b: [f32; 5],
    /// Spectral distance (L2 norm of magnitude difference, normalized)
    pub spectral_distance: f32,
    /// Cross-correlation peak (similarity score 0-1)
    pub correlation: f32,
    /// Estimated fundamental frequency of A and B
    pub pitch_a: (f32, f32), // (hz, confidence)
    pub pitch_b: (f32, f32),
    /// Decay rate: time in seconds for signal to drop 60dB (RT60 estimate)
    pub decay_a: f32,
    pub decay_b: f32,
}

const BAND_EDGES: [f32; 6] = [0.0, 200.0, 500.0, 2000.0, 5000.0, 20000.0];
const BAND_NAMES: [&str; 5] = ["Bass", "Low-Mid", "Mid", "High-Mid", "Treble"];

/// Compute RMS of a signal.
fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// Compute peak absolute value.
fn peak(samples: &[f32]) -> f32 {
    samples.iter().map(|s| s.abs()).fold(0.0f32, f32::max)
}

/// Spectral centroid: weighted average of frequencies by magnitude.
fn spectral_centroid(spec: &spectrum::SpectrumResult) -> f32 {
    let total_mag: f32 = spec.magnitudes.iter().sum();
    if total_mag < 1e-10 {
        return 0.0;
    }
    let weighted: f32 = spec
        .magnitudes
        .iter()
        .zip(spec.frequencies.iter())
        .map(|(m, f)| m * f)
        .sum();
    weighted / total_mag
}

/// Energy per frequency band from a spectrum.
fn band_energy(spec: &spectrum::SpectrumResult) -> [f32; 5] {
    let mut bands = [0.0f32; 5];
    for (i, &mag) in spec.magnitudes.iter().enumerate() {
        let freq = spec.frequencies[i];
        for b in 0..5 {
            if freq >= BAND_EDGES[b] && freq < BAND_EDGES[b + 1] {
                bands[b] += mag * mag;
                break;
            }
        }
    }
    // Normalize: total energy = 1.0
    let total: f32 = bands.iter().sum();
    if total > 1e-10 {
        for b in &mut bands {
            *b /= total;
        }
    }
    bands
}

/// Estimate RT60-like decay: time for RMS envelope to drop 60dB from peak.
fn estimate_decay(samples: &[f32], sample_rate: f32) -> f32 {
    let window = (sample_rate * 0.01) as usize; // 10ms windows
    if samples.len() < window * 2 {
        return 0.0;
    }

    // Compute RMS envelope
    let mut envelope = Vec::new();
    let mut pos = 0;
    while pos + window <= samples.len() {
        let chunk = &samples[pos..pos + window];
        envelope.push(rms(chunk));
        pos += window;
    }

    let peak_rms = envelope.iter().cloned().fold(0.0f32, f32::max);
    if peak_rms < 1e-10 {
        return 0.0;
    }
    // -60dB threshold
    let threshold = peak_rms * 0.001;

    // Find peak position
    let peak_idx = envelope
        .iter()
        .position(|&v| v >= peak_rms * 0.99)
        .unwrap_or(0);

    // Find when it drops below threshold after peak
    for (i, &val) in envelope.iter().enumerate().skip(peak_idx) {
        if val < threshold {
            return (i - peak_idx) as f32 * 0.01; // each window is 10ms
        }
    }
    // Didn't decay fully
    (envelope.len() - peak_idx) as f32 * 0.01
}

/// Normalized cross-correlation peak between two signals.
fn cross_correlation_peak(a: &[f32], b: &[f32]) -> f32 {
    let len = a.len().min(b.len()).min(44100); // max 1 second
    if len == 0 {
        return 0.0;
    }
    let a = &a[..len];
    let b = &b[..len];

    let energy_a: f32 = a.iter().map(|s| s * s).sum();
    let energy_b: f32 = b.iter().map(|s| s * s).sum();
    let norm = (energy_a * energy_b).sqrt();
    if norm < 1e-10 {
        return 0.0;
    }

    // Try lags around 0
    let max_lag = 100;
    let mut best = 0.0f32;
    for lag in 0..=max_lag {
        let mut sum = 0.0f32;
        for i in 0..len - lag {
            sum += a[i] * b[i + lag];
        }
        best = best.max(sum / norm);
    }
    best
}

/// Compare two audio signals and return detailed metrics.
pub fn compare(a: &[f32], b: &[f32], sample_rate: f32) -> CompareResult {
    let fft_size = 8192;
    let spec_a = spectrum::fft(a, sample_rate, fft_size);
    let spec_b = spectrum::fft(b, sample_rate, fft_size);

    // Spectral distance: L2 norm of magnitude difference
    let n = spec_a.magnitudes.len().min(spec_b.magnitudes.len());
    let mag_sum: f32 = spec_a.magnitudes[..n]
        .iter()
        .zip(spec_b.magnitudes[..n].iter())
        .map(|(a, b)| (a - b) * (a - b))
        .sum();
    let norm_a: f32 = spec_a.magnitudes[..n].iter().map(|x| x * x).sum();
    let norm_b: f32 = spec_b.magnitudes[..n].iter().map(|x| x * x).sum();
    let norm = ((norm_a + norm_b) / 2.0).max(1e-10);
    let spectral_distance = (mag_sum / norm).sqrt();

    // Pitch
    let pitch_window = (sample_rate * 0.05) as usize;
    let pitch_a = spectrum::estimate_pitch(
        &a[..pitch_window.min(a.len())],
        sample_rate,
    );
    let pitch_b = spectrum::estimate_pitch(
        &b[..pitch_window.min(b.len())],
        sample_rate,
    );

    CompareResult {
        rms_a: rms(a),
        rms_b: rms(b),
        peak_a: peak(a),
        peak_b: peak(b),
        centroid_a: spectral_centroid(&spec_a),
        centroid_b: spectral_centroid(&spec_b),
        band_energy_a: band_energy(&spec_a),
        band_energy_b: band_energy(&spec_b),
        spectral_distance,
        correlation: cross_correlation_peak(a, b),
        pitch_a,
        pitch_b,
        decay_a: estimate_decay(a, sample_rate),
        decay_b: estimate_decay(b, sample_rate),
    }
}

impl CompareResult {
    /// Format as a human-readable report.
    pub fn report(&self, name_a: &str, name_b: &str) -> String {
        let mut s = String::new();
        s.push_str(&format!(
            "=== A/B Comparison: {} vs {} ===\n\n",
            name_a, name_b
        ));

        // Loudness
        let rms_db_a = 20.0 * self.rms_a.max(1e-10).log10();
        let rms_db_b = 20.0 * self.rms_b.max(1e-10).log10();
        s.push_str(&format!(
            "Loudness (RMS):  A={:.1} dB  B={:.1} dB  (diff={:+.1} dB)\n",
            rms_db_a,
            rms_db_b,
            rms_db_b - rms_db_a,
        ));
        s.push_str(&format!(
            "Peak:            A={:.4}    B={:.4}\n",
            self.peak_a, self.peak_b,
        ));

        // Brightness
        s.push_str(&format!(
            "Brightness:      A={:.0} Hz  B={:.0} Hz  (centroid diff={:+.0} Hz)\n",
            self.centroid_a,
            self.centroid_b,
            self.centroid_b - self.centroid_a,
        ));

        // Band energy
        s.push_str("\nFrequency Balance (% of total energy):\n");
        s.push_str(&format!(
            "  {:10} {:>8} {:>8} {:>8}\n",
            "Band", "A", "B", "Diff"
        ));
        for i in 0..5 {
            let a_pct = self.band_energy_a[i] * 100.0;
            let b_pct = self.band_energy_b[i] * 100.0;
            s.push_str(&format!(
                "  {:10} {:7.1}% {:7.1}% {:+7.1}%\n",
                BAND_NAMES[i],
                a_pct,
                b_pct,
                b_pct - a_pct,
            ));
        }

        // Spectral similarity
        s.push_str(&format!(
            "\nSpectral Distance: {:.4} (0=identical, higher=more different)\n",
            self.spectral_distance
        ));
        s.push_str(&format!(
            "Correlation:       {:.4} (1=identical, 0=unrelated)\n",
            self.correlation
        ));

        // Pitch
        s.push_str(&format!(
            "\nPitch: A={:.1}Hz (conf {:.0}%)  B={:.1}Hz (conf {:.0}%)\n",
            self.pitch_a.0,
            self.pitch_a.1 * 100.0,
            self.pitch_b.0,
            self.pitch_b.1 * 100.0,
        ));

        // Decay
        s.push_str(&format!(
            "Decay (RT60): A={:.2}s  B={:.2}s\n",
            self.decay_a, self.decay_b
        ));

        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compare_identical_signals() {
        let signal: Vec<f32> = (0..4410)
            .map(|i| (i as f32 * 0.1).sin() * 0.5)
            .collect();
        let result = compare(&signal, &signal, 44100.0);
        assert!(
            result.spectral_distance < 0.01,
            "Identical signals should have ~0 distance, got {}",
            result.spectral_distance
        );
        assert!(
            result.correlation > 0.99,
            "Identical signals should have ~1 correlation, got {}",
            result.correlation
        );
    }

    #[test]
    fn test_compare_different_frequencies() {
        let sr = 44100.0;
        let low: Vec<f32> = (0..4410)
            .map(|i| (2.0 * std::f32::consts::PI * 200.0 * i as f32 / sr).sin())
            .collect();
        let high: Vec<f32> = (0..4410)
            .map(|i| (2.0 * std::f32::consts::PI * 4000.0 * i as f32 / sr).sin())
            .collect();
        let result = compare(&low, &high, sr);
        // High frequency should have higher centroid
        assert!(
            result.centroid_b > result.centroid_a,
            "4kHz signal should have higher centroid than 200Hz"
        );
        // Should have significant spectral distance
        assert!(
            result.spectral_distance > 0.1,
            "Different frequencies should have spectral distance > 0.1"
        );
    }

    #[test]
    fn test_band_energy() {
        let sr = 44100.0;
        // Pure 100Hz tone should have most energy in bass band
        let bass: Vec<f32> = (0..44100)
            .map(|i| (2.0 * std::f32::consts::PI * 100.0 * i as f32 / sr).sin())
            .collect();
        let spec = spectrum::fft(&bass, sr, 8192);
        let bands = band_energy(&spec);
        assert!(
            bands[0] > 0.5,
            "100Hz tone should have >50% energy in bass band, got {:.1}%",
            bands[0] * 100.0
        );
    }
}
