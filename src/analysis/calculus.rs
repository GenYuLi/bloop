use rustfft::{num_complex::Complex, FftPlanner};

/// Time-domain differentiation of a signal.
///
/// Computes the discrete derivative: y[n] = (x[n] - x[n-1]) * sample_rate
/// This gives the instantaneous rate of change (velocity of the waveform).
pub fn differentiate(samples: &[f32], sample_rate: f32) -> Vec<f32> {
    if samples.len() < 2 {
        return vec![0.0; samples.len()];
    }

    let mut result = Vec::with_capacity(samples.len());
    result.push(0.0); // First sample has no predecessor

    for i in 1..samples.len() {
        result.push((samples[i] - samples[i - 1]) * sample_rate);
    }

    result
}

/// Second-order time-domain differentiation (acceleration).
///
/// y[n] = (x[n] - 2*x[n-1] + x[n-2]) * sample_rate^2
pub fn differentiate_2nd(samples: &[f32], sample_rate: f32) -> Vec<f32> {
    if samples.len() < 3 {
        return vec![0.0; samples.len()];
    }

    let sr2 = sample_rate * sample_rate;
    let mut result = Vec::with_capacity(samples.len());
    result.push(0.0);
    result.push(0.0);

    for i in 2..samples.len() {
        result.push((samples[i] - 2.0 * samples[i - 1] + samples[i - 2]) * sr2);
    }

    result
}

/// Time-domain integration (cumulative sum / running integral).
///
/// y[n] = sum(x[0..n]) / sample_rate
/// This is the "area under the curve" of the waveform.
pub fn integrate(samples: &[f32], sample_rate: f32) -> Vec<f32> {
    let dt = 1.0 / sample_rate;
    let mut result = Vec::with_capacity(samples.len());
    let mut sum = 0.0;

    for &s in samples {
        sum += s * dt;
        result.push(sum);
    }

    result
}

/// Running energy (cumulative squared amplitude).
///
/// E[n] = sum(x[0..n]^2) / sample_rate
/// Shows how energy accumulates over time.
pub fn energy_cumulative(samples: &[f32], sample_rate: f32) -> Vec<f32> {
    let dt = 1.0 / sample_rate;
    let mut result = Vec::with_capacity(samples.len());
    let mut energy = 0.0;

    for &s in samples {
        energy += s * s * dt;
        result.push(energy);
    }

    result
}

/// RMS energy in a sliding window.
///
/// Useful for visualizing the loudness envelope of a signal.
pub fn rms_envelope(samples: &[f32], window_size: usize) -> Vec<f32> {
    let half = window_size / 2;
    let mut result = Vec::with_capacity(samples.len());

    for i in 0..samples.len() {
        let start = if i >= half { i - half } else { 0 };
        let end = (i + half).min(samples.len());
        let rms: f32 = samples[start..end]
            .iter()
            .map(|s| s * s)
            .sum::<f32>()
            / (end - start) as f32;
        result.push(rms.sqrt());
    }

    result
}

/// Frequency-domain differentiation.
///
/// Multiplies the FFT spectrum by jω (i.e., scales each bin by its frequency
/// and shifts phase by +90°). This is the Fourier transform of d/dt.
///
/// Input: time-domain signal. Output: time-domain differentiated signal.
pub fn differentiate_frequency_domain(samples: &[f32], sample_rate: f32) -> Vec<f32> {
    let n = samples.len();

    // Forward FFT
    let mut buffer: Vec<Complex<f32>> = samples
        .iter()
        .map(|&s| Complex::new(s, 0.0))
        .collect();

    let mut planner = FftPlanner::new();
    let fft_forward = planner.plan_fft_forward(n);
    fft_forward.process(&mut buffer);

    // Multiply by jω: H(ω) → jω * H(ω)
    // For bin k: ω = 2π * k * sample_rate / N
    // jω multiplication: multiply by Complex(0, ω)
    let freq_resolution = sample_rate / n as f32;
    for k in 0..n {
        let freq = if k <= n / 2 {
            k as f32 * freq_resolution
        } else {
            -((n - k) as f32) * freq_resolution
        };
        let omega = 2.0 * std::f32::consts::PI * freq;
        // Multiply by j*omega: (a+bi) * (0+omega*i) = (-b*omega + a*omega*i)
        let old = buffer[k];
        buffer[k] = Complex::new(-old.im * omega, old.re * omega);
    }

    // Inverse FFT
    let fft_inverse = planner.plan_fft_inverse(n);
    fft_inverse.process(&mut buffer);

    // Normalize and extract real part
    let scale = 1.0 / n as f32;
    buffer.iter().map(|c| c.re * scale).collect()
}

/// Frequency-domain integration.
///
/// Divides the FFT spectrum by jω (inverse of differentiation).
/// DC component (bin 0) is set to 0 to avoid divergence.
pub fn integrate_frequency_domain(samples: &[f32], sample_rate: f32) -> Vec<f32> {
    let n = samples.len();

    let mut buffer: Vec<Complex<f32>> = samples
        .iter()
        .map(|&s| Complex::new(s, 0.0))
        .collect();

    let mut planner = FftPlanner::new();
    let fft_forward = planner.plan_fft_forward(n);
    fft_forward.process(&mut buffer);

    // Divide by jω: H(ω) → H(ω) / (jω)
    let freq_resolution = sample_rate / n as f32;
    buffer[0] = Complex::new(0.0, 0.0); // Zero DC to avoid divergence

    for k in 1..n {
        let freq = if k <= n / 2 {
            k as f32 * freq_resolution
        } else {
            -((n - k) as f32) * freq_resolution
        };
        let omega = 2.0 * std::f32::consts::PI * freq;
        if omega.abs() > 1e-6 {
            // Divide by j*omega: (a+bi) / (j*omega) = (b/omega - a*j/omega)
            // = (b/omega) + i*(-a/omega)
            let old = buffer[k];
            buffer[k] = Complex::new(old.im / omega, -old.re / omega);
        } else {
            buffer[k] = Complex::new(0.0, 0.0);
        }
    }

    let fft_inverse = planner.plan_fft_inverse(n);
    fft_inverse.process(&mut buffer);

    let scale = 1.0 / n as f32;
    buffer.iter().map(|c| c.re * scale).collect()
}
