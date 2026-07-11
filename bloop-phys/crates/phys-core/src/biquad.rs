//! Second-order biquad filter (Direct Form II Transposed).
//!
//! Used primarily as a frequency-dependent loss filter in waveguide strings.
//! The loss filter models the physical decay rate τ_n = 1/(b₁ + b₂(2πf_n)²),
//! where b₁ is air resistance (frequency-independent) and b₂ is internal
//! friction (frequency-dependent).
//!
//! Direct Form II Transposed chosen for better numerical behavior with f64.
//!
//! Key references:
//! - Bank & Sujbert 2005: "Generation of longitudinal vibrations in piano strings"
//! - Bank 2000: "Physics-based sound synthesis of the piano" (PhD thesis)
//! - Audio EQ Cookbook (Bristow-Johnson)

use std::f64::consts::PI;

/// Biquad filter type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BiquadType {
    LowPass,
    HighPass,
    BandPass,
    /// Peaking/Bell EQ filter.
    Peaking,
    /// First-order-equivalent allpass via biquad structure.
    AllPass,
    /// Loss filter designed from damping parameters (Bank 2000).
    /// Not user-constructible — use `Biquad::loss_filter()`.
    Loss,
}

/// Second-order biquad filter (Direct Form II Transposed).
///
/// Transfer function:
///   H(z) = (b₀ + b₁z⁻¹ + b₂z⁻²) / (1 + a₁z⁻¹ + a₂z⁻²)
///
/// Normalized so a₀ = 1.
#[derive(Debug, Clone)]
pub struct Biquad {
    filter_type: BiquadType,
    // Coefficients (normalized: a0 = 1)
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    // Direct Form II Transposed state
    s1: f64,
    s2: f64,
}

impl Biquad {
    /// Create a lowpass biquad filter.
    pub fn lowpass(cutoff: f64, q: f64, sample_rate: f64) -> Self {
        let mut f = Self::identity(BiquadType::LowPass);
        f.compute_coefficients(cutoff, q, 0.0, sample_rate);
        f
    }

    /// Create a highpass biquad filter.
    pub fn highpass(cutoff: f64, q: f64, sample_rate: f64) -> Self {
        let mut f = Self::identity(BiquadType::HighPass);
        f.compute_coefficients(cutoff, q, 0.0, sample_rate);
        f
    }

    /// Create a bandpass biquad filter.
    pub fn bandpass(center: f64, q: f64, sample_rate: f64) -> Self {
        let mut f = Self::identity(BiquadType::BandPass);
        f.compute_coefficients(center, q, 0.0, sample_rate);
        f
    }

    /// Create a peaking EQ biquad filter.
    pub fn peaking(center: f64, q: f64, gain_db: f64, sample_rate: f64) -> Self {
        let mut f = Self::identity(BiquadType::Peaking);
        f.compute_coefficients(center, q, gain_db, sample_rate);
        f
    }

    /// Design a frequency-dependent loss filter for a waveguide string.
    ///
    /// In a waveguide loop, the signal passes through this filter once per
    /// round trip (period T₀ = 1/f₀). The per-round-trip attenuation target:
    ///
    ///   g(f) = exp(-(b₁ + b₂(2πf)²) / f₀)
    ///
    /// Implemented as a biquad lowpass whose cutoff is placed at the frequency
    /// where g drops to ρ/√2 (the −3 dB point relative to fundamental gain ρ).
    /// The overall gain is scaled so that the filter gain at f₀ matches ρ exactly.
    ///
    /// This approach is robust for all pitch ranges, including bass strings
    /// where a simple one-pole filter would become unstable.
    ///
    /// - `b1`: Frequency-independent damping coefficient (1/s)
    /// - `b2`: Frequency-dependent damping coefficient (1/(rad²·s))
    /// - `fundamental_hz`: Fundamental frequency of the string
    /// - `sample_rate`: Sample rate in Hz
    ///
    /// Reference: Bank 2000, eq. (3.16)-(3.20)
    pub fn loss_filter(b1: f64, b2: f64, fundamental_hz: f64, sample_rate: f64) -> Self {
        // Per-round-trip gain at the fundamental
        let omega1 = 2.0 * PI * fundamental_hz;
        let decay_f0 = b1 + b2 * omega1 * omega1;
        let rho = (-decay_f0 / fundamental_hz).exp();

        // Find the −3 dB cutoff frequency (where g = ρ/√2)
        // Solve: b1 + b2*(2πfc)² = −f0 * ln(ρ/√2)
        let target_decay = -fundamental_hz * (rho * std::f64::consts::FRAC_1_SQRT_2).ln();
        let four_pi_sq = 4.0 * PI * PI;
        let fc_sq = (target_decay - b1).max(0.0) / (b2 * four_pi_sq);
        let fc = fc_sq.sqrt().min(sample_rate * 0.45);

        // If cutoff exceeds Nyquist, the loss is nearly flat:
        // just apply uniform per-round-trip gain ρ.
        if fc >= sample_rate * 0.44 {
            return Self {
                filter_type: BiquadType::Loss,
                b0: rho,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
                s1: 0.0,
                s2: 0.0,
            };
        }

        // Design Butterworth lowpass at fc (Q = 1/√2)
        let mut bq = Self::lowpass(fc, std::f64::consts::FRAC_1_SQRT_2, sample_rate);

        // Scale so gain at the fundamental = ρ exactly
        let mag_at_f0 = bq.magnitude_at(fundamental_hz, sample_rate);
        let scale = if mag_at_f0 > 1e-10 {
            rho / mag_at_f0
        } else {
            rho
        };
        bq.b0 *= scale;
        bq.b1 *= scale;
        bq.b2 *= scale;
        bq.filter_type = BiquadType::Loss;
        bq
    }

    /// Create from raw coefficients (for advanced use).
    pub fn from_coefficients(b0: f64, b1: f64, b2: f64, a1: f64, a2: f64) -> Self {
        Self {
            filter_type: BiquadType::Loss,
            b0,
            b1,
            b2,
            a1,
            a2,
            s1: 0.0,
            s2: 0.0,
        }
    }

    /// Process one sample (Direct Form II Transposed).
    ///
    /// DF2T has better numerical properties than DF1 for f64 coefficients.
    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let output = self.b0 * input + self.s1;
        self.s1 = self.b1 * input - self.a1 * output + self.s2;
        self.s2 = self.b2 * input - self.a2 * output;
        output
    }

    /// Get the magnitude response at a given frequency.
    pub fn magnitude_at(&self, freq: f64, sample_rate: f64) -> f64 {
        let w = 2.0 * PI * freq / sample_rate;
        let cos_w = w.cos();
        let cos_2w = (2.0 * w).cos();
        let sin_w = w.sin();
        let sin_2w = (2.0 * w).sin();

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -(self.b1 * sin_w + self.b2 * sin_2w);
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -(self.a1 * sin_w + self.a2 * sin_2w);

        let num_mag = (num_re * num_re + num_im * num_im).sqrt();
        let den_mag = (den_re * den_re + den_im * den_im).sqrt();

        if den_mag < 1e-15 {
            0.0
        } else {
            num_mag / den_mag
        }
    }

    /// Reset filter state.
    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    /// Get the filter type.
    pub fn filter_type(&self) -> BiquadType {
        self.filter_type
    }

    // --- Private ---

    fn identity(ft: BiquadType) -> Self {
        Self {
            filter_type: ft,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            s1: 0.0,
            s2: 0.0,
        }
    }

    fn compute_coefficients(&mut self, freq: f64, q: f64, gain_db: f64, sample_rate: f64) {
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);

        let (b0, b1, b2, a0, a1, a2) = match self.filter_type {
            BiquadType::LowPass => {
                let b1 = 1.0 - cos_w0;
                let b0 = b1 / 2.0;
                let b2 = b0;
                let a0 = 1.0 + alpha;
                let a1 = -2.0 * cos_w0;
                let a2 = 1.0 - alpha;
                (b0, b1, b2, a0, a1, a2)
            }
            BiquadType::HighPass => {
                let bc = 1.0 + cos_w0;
                let b0 = bc / 2.0;
                let b1 = -(1.0 + cos_w0);
                let b2 = b0;
                let a0 = 1.0 + alpha;
                let a1 = -2.0 * cos_w0;
                let a2 = 1.0 - alpha;
                (b0, b1, b2, a0, a1, a2)
            }
            BiquadType::BandPass => {
                let b0 = alpha;
                let b1 = 0.0;
                let b2 = -alpha;
                let a0 = 1.0 + alpha;
                let a1 = -2.0 * cos_w0;
                let a2 = 1.0 - alpha;
                (b0, b1, b2, a0, a1, a2)
            }
            BiquadType::Peaking => {
                let a_lin = 10.0_f64.powf(gain_db / 40.0);
                let b0 = 1.0 + alpha * a_lin;
                let b1 = -2.0 * cos_w0;
                let b2 = 1.0 - alpha * a_lin;
                let a0 = 1.0 + alpha / a_lin;
                let a1 = -2.0 * cos_w0;
                let a2 = 1.0 - alpha / a_lin;
                (b0, b1, b2, a0, a1, a2)
            }
            BiquadType::AllPass => {
                let b0 = 1.0 - alpha;
                let b1 = -2.0 * cos_w0;
                let b2 = 1.0 + alpha;
                let a0 = 1.0 + alpha;
                let a1 = -2.0 * cos_w0;
                let a2 = 1.0 - alpha;
                (b0, b1, b2, a0, a1, a2)
            }
            BiquadType::Loss => {
                // Loss filter uses loss_filter() constructor directly
                return;
            }
        };

        // Normalize
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lowpass_dc_unity() {
        let bq = Biquad::lowpass(1000.0, 0.707, 44100.0);
        let mag = bq.magnitude_at(0.0, 44100.0);
        assert!((mag - 1.0).abs() < 0.01, "LP DC gain = {mag}, expected 1.0");
    }

    #[test]
    fn test_lowpass_attenuates_high() {
        let bq = Biquad::lowpass(1000.0, 0.707, 44100.0);
        let mag_hi = bq.magnitude_at(10000.0, 44100.0);
        assert!(mag_hi < 0.1, "LP should attenuate 10kHz, got {mag_hi}");
    }

    #[test]
    fn test_loss_filter_decay_profile() {
        // C4: b1=0.38, b2=1.5e-8
        let sr = 44100.0;
        let f1 = 261.63;
        let loss = Biquad::loss_filter(0.38, 1.5e-8, f1, sr);

        // Per-round-trip gain at fundamental: should be ~0.998
        let g_f1 = loss.magnitude_at(f1, sr);
        assert!(
            g_f1 > 0.99 && g_f1 < 1.0,
            "loss gain at f1 = {g_f1}, expected ~0.998"
        );

        // Gain at 5kHz should be significantly lower
        let g_5k = loss.magnitude_at(5000.0, sr);
        assert!(
            g_5k < g_f1,
            "loss at 5kHz ({g_5k}) should be < loss at f1 ({g_f1})"
        );
    }

    #[test]
    fn test_loss_filter_monotonic_decay() {
        let loss = Biquad::loss_filter(0.3, 1.5e-8, 440.0, 44100.0);
        let freqs = [440.0, 1000.0, 2000.0, 5000.0, 10000.0];
        let gains: Vec<f64> = freqs
            .iter()
            .map(|&f| loss.magnitude_at(f, 44100.0))
            .collect();
        for i in 1..gains.len() {
            assert!(
                gains[i] <= gains[i - 1] + 1e-6,
                "loss not monotonically decreasing: {gains:?}"
            );
        }
    }

    #[test]
    fn test_loss_filter_bass_string() {
        // A0 (27.5 Hz) — previously caused instability with one-pole design
        let sr = 44100.0;
        let f0 = 27.5;
        let loss = Biquad::loss_filter(0.26, 1.5e-8, f0, sr);

        let g_f0 = loss.magnitude_at(f0, sr);
        assert!(
            g_f0 > 0.95 && g_f0 < 1.0,
            "A0 loss gain at f0 = {g_f0}, expected ~0.99"
        );

        // Process a sine wave — should NOT produce static or instability
        let mut max_out = 0.0_f64;
        let mut bq = loss;
        for i in 0..44100 {
            let input = (2.0 * PI * f0 * i as f64 / sr).sin();
            let out = bq.process(input);
            max_out = max_out.max(out.abs());
        }
        assert!(
            max_out < 2.0,
            "A0 loss filter should be stable, max_out = {max_out}"
        );
    }

    #[test]
    fn test_loss_filter_treble_string() {
        // C7 (2093 Hz) — cutoff should be near/above Nyquist → nearly flat
        let sr = 44100.0;
        let f0 = 2093.0;
        let loss = Biquad::loss_filter(0.49, 1.5e-8, f0, sr);

        let g_f0 = loss.magnitude_at(f0, sr);
        assert!(
            g_f0 > 0.99 && g_f0 < 1.0,
            "C7 loss gain at f0 = {g_f0}, expected ~0.999"
        );
    }

    #[test]
    fn test_process_matches_magnitude() {
        let mut bq = Biquad::lowpass(2000.0, 0.707, 44100.0);
        let freq = 1000.0;
        let sr = 44100.0;

        let mut max_output = 0.0_f64;
        for i in 0..4410 {
            let input = (2.0 * PI * freq * i as f64 / sr).sin();
            let output = bq.process(input);
            if i >= 2000 {
                max_output = max_output.max(output.abs());
            }
        }

        let expected = bq.magnitude_at(freq, sr);
        assert!(
            (max_output - expected).abs() < 0.05,
            "process gain {max_output} vs magnitude {expected}"
        );
    }

    #[test]
    fn test_reset() {
        let mut bq = Biquad::lowpass(1000.0, 0.707, 44100.0);
        bq.process(1.0);
        bq.process(0.5);
        bq.reset();
        let out = bq.process(0.0);
        assert_eq!(out, 0.0);
    }
}
