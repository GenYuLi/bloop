use rustfft::{num_complex::Complex, FftPlanner};

/// Linear convolution of two signals.
///
/// This is the mathematical operation (f * g)(t) = ∫ f(τ)g(t-τ) dτ.
///
/// For audio: convolving a signal with an impulse response (IR) applies
/// that room's reverb to the signal. Convolving with a short kernel
/// applies a filter.
///
/// Uses FFT for O(n log n) performance when inputs are large.
pub fn convolve(signal: &[f32], kernel: &[f32]) -> Vec<f32> {
    let output_len = signal.len() + kernel.len() - 1;

    // For short kernels, use direct convolution
    if kernel.len() < 64 {
        return convolve_direct(signal, kernel);
    }

    // FFT-based convolution (overlap-add would be better for streaming,
    // but this is for offline analysis)
    let fft_size = output_len.next_power_of_two();

    let mut planner = FftPlanner::new();
    let fft_forward = planner.plan_fft_forward(fft_size);
    let fft_inverse = planner.plan_fft_inverse(fft_size);

    // Zero-pad both signals to fft_size
    let mut sig_buf: Vec<Complex<f32>> = signal
        .iter()
        .map(|&s| Complex::new(s, 0.0))
        .chain(std::iter::repeat(Complex::new(0.0, 0.0)))
        .take(fft_size)
        .collect();

    let mut ker_buf: Vec<Complex<f32>> = kernel
        .iter()
        .map(|&s| Complex::new(s, 0.0))
        .chain(std::iter::repeat(Complex::new(0.0, 0.0)))
        .take(fft_size)
        .collect();

    // Forward FFT both
    fft_forward.process(&mut sig_buf);
    fft_forward.process(&mut ker_buf);

    // Pointwise multiplication in frequency domain
    for i in 0..fft_size {
        sig_buf[i] *= ker_buf[i];
    }

    // Inverse FFT
    fft_inverse.process(&mut sig_buf);

    // Normalize and truncate
    let scale = 1.0 / fft_size as f32;
    sig_buf
        .iter()
        .take(output_len)
        .map(|c| c.re * scale)
        .collect()
}

/// Direct (time-domain) convolution. Best for short kernels.
fn convolve_direct(signal: &[f32], kernel: &[f32]) -> Vec<f32> {
    let output_len = signal.len() + kernel.len() - 1;
    let mut output = vec![0.0; output_len];

    for (i, &s) in signal.iter().enumerate() {
        for (j, &k) in kernel.iter().enumerate() {
            output[i + j] += s * k;
        }
    }

    output
}

/// Cross-correlation of two signals.
///
/// Measures similarity between signal_a and signal_b at different time lags.
/// Useful for finding echoes, delays, or similar patterns.
pub fn cross_correlate(signal_a: &[f32], signal_b: &[f32], max_lag: usize) -> Vec<f32> {
    let mut result = Vec::with_capacity(2 * max_lag + 1);

    for lag in (-(max_lag as i64))..=(max_lag as i64) {
        let mut sum = 0.0;
        let mut count = 0;

        for i in 0..signal_a.len() {
            let j = i as i64 + lag;
            if j >= 0 && (j as usize) < signal_b.len() {
                sum += signal_a[i] * signal_b[j as usize];
                count += 1;
            }
        }

        if count > 0 {
            result.push(sum / count as f32);
        } else {
            result.push(0.0);
        }
    }

    result
}

/// Generate a simple impulse response for reverb simulation.
///
/// Creates an exponentially decaying series of echoes.
/// - `decay`: decay rate (higher = faster fade)
/// - `density`: number of reflections per second
/// - `duration_sec`: length of the IR
/// - `sample_rate`: in Hz
pub fn generate_reverb_ir(
    decay: f32,
    density: f32,
    duration_sec: f32,
    sample_rate: f32,
) -> Vec<f32> {
    let num_samples = (duration_sec * sample_rate) as usize;
    let mut ir = vec![0.0; num_samples];

    // Initial impulse
    ir[0] = 1.0;

    // Early reflections (sparse, distinct)
    let reflection_interval = (sample_rate / density) as usize;
    let mut rng_state: u32 = 42;

    for i in (reflection_interval..num_samples).step_by(reflection_interval.max(1)) {
        let t = i as f32 / sample_rate;
        let amplitude = (-decay * t).exp();
        // Pseudo-random sign and slight amplitude variation
        rng_state = rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
        let sign = if rng_state & 1 == 0 { 1.0 } else { -1.0 };
        let variation = 0.7 + 0.3 * (rng_state as f32 / u32::MAX as f32);
        ir[i] = amplitude * sign * variation;
    }

    ir
}
