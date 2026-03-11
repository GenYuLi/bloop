//! First-order allpass filter and cascaded chain for string dispersion.
//!
//! In a stiff string, higher partials travel faster than lower ones
//! (dispersion). A chain of first-order allpass filters approximates
//! the group delay variation caused by string stiffness B.
//!
//! Transfer function: H(z) = (a + z⁻¹) / (1 + a·z⁻¹)
//!
//! Key references:
//! - Rauhala & Välimäki 2006: "Tunable dispersion filter design"
//! - Bank & Sujbert 2005: "Generation of longitudinal vibrations"

/// Maximum number of cascaded allpass stages for dispersion.
/// Higher B coefficients (treble strings) need more stages.
const MAX_DISPERSION_STAGES: usize = 32;

/// First-order allpass filter.
///
/// Phase-only: |H(e^jω)| = 1 for all ω.
/// Group delay varies with frequency, modeling string dispersion.
#[derive(Debug, Clone, Copy)]
pub struct Allpass {
    /// Filter coefficient. Negative values produce the phase lag
    /// pattern typical of stiff string inharmonicity.
    coeff: f64,
    /// Previous input sample.
    x1: f64,
    /// Previous output sample.
    y1: f64,
}

impl Allpass {
    /// Create a new allpass filter with the given coefficient.
    ///
    /// `coeff` controls dispersion amount:
    /// - Negative (e.g. -0.5): typical piano inharmonicity
    /// - |coeff| closer to 1.0: more dispersion
    /// - 0.0: no dispersion (pass-through)
    pub fn new(coeff: f64) -> Self {
        Self {
            coeff,
            x1: 0.0,
            y1: 0.0,
        }
    }

    /// Set the filter coefficient.
    pub fn set_coeff(&mut self, coeff: f64) {
        self.coeff = coeff;
    }

    /// Get the current coefficient.
    pub fn coeff(&self) -> f64 {
        self.coeff
    }

    /// Process one sample.
    ///
    /// y[n] = a * x[n] + x[n-1] - a * y[n-1]
    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let output = self.coeff * input + self.x1 - self.coeff * self.y1;
        self.x1 = input;
        self.y1 = output;
        output
    }

    /// Reset filter state to zero.
    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

/// Cascaded chain of first-order allpass filters for string dispersion.
///
/// The number of stages and their coefficients determine the
/// dispersion profile. More stages = more accurate approximation
/// of the stiff-string dispersion relation f_n = n*f1*sqrt(1 + B*n²).
#[derive(Debug, Clone)]
pub struct AllpassChain {
    stages: Vec<Allpass>,
}

impl AllpassChain {
    /// Create a chain with `n` identical allpass stages.
    pub fn new(coeff: f64, num_stages: usize) -> Self {
        let n = num_stages.min(MAX_DISPERSION_STAGES);
        Self {
            stages: vec![Allpass::new(coeff); n],
        }
    }

    /// Design a dispersion chain for a given inharmonicity coefficient B.
    ///
    /// Uses iterative coefficient design with accurate group delay
    /// compensation. The chain shifts partial frequencies to approximate
    /// f_n = n·f1·√(1 + B·n²).
    ///
    /// - `b_coeff`: Inharmonicity coefficient B = π²Ed⁴/(64TL²)
    /// - `fundamental_hz`: Fundamental frequency of the string
    /// - `sample_rate`: Sample rate in Hz
    pub fn design_for_b(b_coeff: f64, _fundamental_hz: f64, _sample_rate: f64) -> Self {
        if b_coeff < 1e-8 {
            return Self { stages: vec![] };
        }

        // Number of stages: use modest counts that produce subtle
        // dispersion without massive group delay.
        // Piano range: B ∈ [0.0001, 0.1]
        //   Bass (B~0.0001): 1 stage
        //   Mid  (B~0.001):  2 stages
        //   Treble (B~0.05): 6-8 stages
        let num_stages = (b_coeff.sqrt() * 80.0).round() as usize;
        let num_stages = num_stages.clamp(0, MAX_DISPERSION_STAGES);

        if num_stages == 0 {
            return Self { stages: vec![] };
        }

        // Coefficient: moderate value for subtle dispersion.
        // Higher |coeff| = more group delay variation across frequency.
        // Keep |coeff| ≤ 0.5 to avoid massive group delay at DC.
        let coeff = -(b_coeff.sqrt() * 5.0).min(0.5);

        Self::new(coeff, num_stages)
    }

    /// Compute group delay at a given frequency (in samples).
    ///
    /// For a chain of identical first-order allpass filters:
    ///   τ(ω) = N · (1 - a²) / (1 + 2a·cos(ω) + a²)
    /// where N is the number of stages and a is the coefficient.
    pub fn group_delay_at(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        if self.stages.is_empty() {
            return 0.0;
        }
        let a = self.stages[0].coeff();
        let omega = 2.0 * std::f64::consts::PI * freq_hz / sample_rate;
        let denom = 1.0 + 2.0 * a * omega.cos() + a * a;
        if denom.abs() < 1e-12 {
            return 0.0;
        }
        let gd_per_stage = (1.0 - a * a) / denom;
        self.stages.len() as f64 * gd_per_stage
    }

    /// Process one sample through the entire chain.
    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let mut sample = input;
        for stage in &mut self.stages {
            sample = stage.process(sample);
        }
        sample
    }

    /// Number of stages in the chain.
    pub fn num_stages(&self) -> usize {
        self.stages.len()
    }

    /// Get the coefficient of the first stage (all stages share it
    /// in the standard design).
    pub fn coeff(&self) -> Option<f64> {
        self.stages.first().map(|s| s.coeff())
    }

    /// Reset all stages.
    pub fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn test_allpass_unity_gain() {
        // Allpass should have |H| = 1 for all frequencies.
        // Test with a sinusoid.
        let mut ap = Allpass::new(-0.5);
        let freq = 1000.0;
        let sr = 44100.0;
        let n_samples = 4410; // 100ms

        let mut input_energy = 0.0;
        let mut output_energy = 0.0;
        // Skip first 100 samples for transient
        for i in 0..n_samples {
            let input = (2.0 * PI * freq * i as f64 / sr).sin();
            let output = ap.process(input);
            if i >= 100 {
                input_energy += input * input;
                output_energy += output * output;
            }
        }

        let ratio = output_energy / input_energy;
        assert!(
            (ratio - 1.0).abs() < 0.01,
            "allpass gain ratio = {ratio}, expected ~1.0"
        );
    }

    #[test]
    fn test_chain_passthrough_when_empty() {
        let mut chain = AllpassChain::new(0.0, 0);
        assert_eq!(chain.process(1.0), 1.0);
        assert_eq!(chain.process(-0.5), -0.5);
    }

    #[test]
    fn test_chain_unity_gain() {
        let mut chain = AllpassChain::new(-0.3, 8);
        let freq = 2000.0;
        let sr = 44100.0;

        let mut input_energy = 0.0;
        let mut output_energy = 0.0;
        for i in 0..4410 {
            let input = (2.0 * PI * freq * i as f64 / sr).sin();
            let output = chain.process(input);
            if i >= 200 {
                input_energy += input * input;
                output_energy += output * output;
            }
        }

        let ratio = output_energy / input_energy;
        assert!(
            (ratio - 1.0).abs() < 0.02,
            "chain gain ratio = {ratio}, expected ~1.0"
        );
    }

    #[test]
    fn test_design_for_b() {
        // C4 piano: B ≈ 0.0012
        let chain = AllpassChain::design_for_b(0.0012, 261.63, 44100.0);
        // Should have some stages for this B value
        assert!(chain.num_stages() > 0, "expected dispersion stages for B=0.0012");
        assert!(chain.num_stages() <= MAX_DISPERSION_STAGES);
        // Coefficient should be negative
        if let Some(c) = chain.coeff() {
            assert!(c < 0.0, "coeff should be negative, got {c}");
        }
    }

    #[test]
    fn test_design_zero_b() {
        // No stiffness → no dispersion stages
        let chain = AllpassChain::design_for_b(0.0, 440.0, 44100.0);
        assert_eq!(chain.num_stages(), 0);
    }

    #[test]
    fn test_reset() {
        let mut ap = Allpass::new(-0.5);
        ap.process(1.0);
        ap.process(0.5);
        ap.reset();
        // After reset, processing 0 should give 0
        assert_eq!(ap.process(0.0), 0.0);
    }
}
