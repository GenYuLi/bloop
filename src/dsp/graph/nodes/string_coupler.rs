use crate::dsp::delay_line::DelayLine;
use crate::dsp::filter::OnePole;
use crate::dsp::graph::node::DspNode;
use crate::synth::instrument::ParamDescriptor;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const NUM_STRINGS: usize = 6;

/// Standard guitar open-string frequencies (E2, A2, D3, G3, B3, E4)
const OPEN_STRING_FREQS: [f32; NUM_STRINGS] = [82.41, 110.00, 146.83, 196.00, 246.94, 329.63];

/// Fraction of mixed string signal fed into each sympathetic resonator.
/// Very small to avoid feedback buildup — bridge coupling is subtle.
const DEFAULT_COUPLING: f32 = 0.003;

/// Output mix level for sympathetic resonance
const DEFAULT_MIX: f32 = 0.15;

/// Feedback inside each resonator delay line (controls sustain).
/// Must be < 1.0 to decay. Higher = longer ring.
const RESONATOR_FEEDBACK: f32 = 0.9985;

/// One-pole damping coefficient for resonators.
/// Higher = darker tone, faster high-frequency decay.
const RESONATOR_DAMPING: f32 = 0.12;

/// KS two-point averaging blend factor
const KS_BLEND: f32 = 0.5;

// ---------------------------------------------------------------------------
// SympatheticResonator — one open-string resonator
// ---------------------------------------------------------------------------

struct SympatheticResonator {
    delay_line: DelayLine,
    damping: OnePole,
    prev_sample: f32,
    freq: f32,
}

impl SympatheticResonator {
    fn new(freq: f32, sample_rate: f32) -> Self {
        Self {
            delay_line: DelayLine::for_frequency(freq, sample_rate),
            damping: OnePole::new(RESONATOR_DAMPING),
            prev_sample: 0.0,
            freq,
        }
    }

    fn reset(&mut self, freq: f32, sample_rate: f32) {
        self.freq = freq;
        self.delay_line = DelayLine::for_frequency(freq, sample_rate);
        self.damping.reset();
        self.prev_sample = 0.0;
    }

    /// Process one sample. Input is the coupling signal from other strings.
    /// Returns the resonator's vibration output.
    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let output = self.delay_line.read();

        // KS two-point averaging
        let averaged = KS_BLEND * output + (1.0 - KS_BLEND) * self.prev_sample;
        self.prev_sample = output;

        // One-pole damping
        let filtered = self.damping.process(averaged);

        // Feedback loop + new coupling energy
        self.delay_line.write(filtered * RESONATOR_FEEDBACK + input);

        output
    }
}

// ---------------------------------------------------------------------------
// StringCoupler — sympathetic resonance for guitar-family instruments
// ---------------------------------------------------------------------------

/// Sympathetic string resonance for guitar-family instruments.
///
/// Models energy transfer between strings via the bridge. When one string
/// vibrates, its energy excites other strings at their natural frequencies.
/// Most audible when open strings share harmonics with the played note
/// (e.g., playing A on the 6th string excites the open A string).
///
/// Contains 6 resonators tuned to standard guitar open-string frequencies.
/// The mixed signal from active strings is fed into inactive resonators,
/// which naturally respond to harmonics of their tuned frequency via
/// Karplus-Strong delay-line feedback.
pub struct StringCoupler {
    resonators: [SympatheticResonator; NUM_STRINGS],
    /// Which strings are currently being played (bypass their resonator)
    active_mask: [bool; NUM_STRINGS],
    /// Fraction of input signal fed into each resonator
    coupling: f32,
    /// Output level of sympathetic resonance
    mix: f32,
    sample_rate: f32,
}

impl StringCoupler {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            resonators: std::array::from_fn(|i| {
                SympatheticResonator::new(OPEN_STRING_FREQS[i], sample_rate)
            }),
            active_mask: [false; NUM_STRINGS],
            coupling: DEFAULT_COUPLING,
            mix: DEFAULT_MIX,
            sample_rate,
        }
    }

    /// Mark a string as active (being played directly).
    /// Active strings' resonators are bypassed to avoid doubling.
    #[inline]
    pub fn set_active(&mut self, idx: usize, active: bool) {
        if idx < NUM_STRINGS {
            self.active_mask[idx] = active;
        }
    }

    /// Process one sample of sympathetic resonance.
    ///
    /// `input`: mixed output from all active strings.
    /// Returns: sympathetic resonance signal to be added to the output.
    #[inline]
    pub fn process_one(&mut self, input: f32) -> f32 {
        let coupling_signal = input * self.coupling;
        let mut output = 0.0;
        for i in 0..NUM_STRINGS {
            if self.active_mask[i] {
                // Active string: tick resonator with zero input to maintain state
                // continuity, but don't add to output (the real string does that)
                self.resonators[i].process(0.0);
            } else {
                output += self.resonators[i].process(coupling_signal);
            }
        }
        output * self.mix
    }

    /// Update sample rate and re-tune all resonators.
    pub fn update_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        for (i, &freq) in OPEN_STRING_FREQS.iter().enumerate() {
            self.resonators[i].reset(freq, rate);
        }
    }
}

// ---------------------------------------------------------------------------
// DspNode implementation — for graph-based usage
// ---------------------------------------------------------------------------

impl DspNode for StringCoupler {
    fn name(&self) -> &str {
        "string_coupler"
    }

    fn num_inputs(&self) -> usize {
        1
    }

    fn num_outputs(&self) -> usize {
        1
    }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        for (i, out) in outputs[0].iter_mut().enumerate() {
            let x = input.get(i).copied().unwrap_or(0.0);
            *out = self.process_one(x);
        }
    }

    fn set_param(&mut self, id: &str, value: f32) {
        match id {
            "coupling" => self.coupling = value.clamp(0.0, 0.1),
            "mix" => self.mix = value.clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "coupling" => Some(self.coupling),
            "mix" => Some(self.mix),
            _ => None,
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "coupling",
                name: "Coupling",
                min: 0.0,
                max: 0.1,
                default: DEFAULT_COUPLING,
                value: self.coupling,
                unit: "",
                step: 0.001,
            },
            ParamDescriptor {
                id: "mix",
                name: "Mix",
                min: 0.0,
                max: 1.0,
                default: DEFAULT_MIX,
                value: self.mix,
                unit: "",
                step: 0.01,
            },
        ]
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.update_sample_rate(rate);
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resonators_ring_after_impulse() {
        let sr = 44100.0;
        let mut coupler = StringCoupler::new(sr);

        // Feed impulse
        coupler.process_one(1.0);

        // Process silence — resonators should continue ringing
        let mut has_output = false;
        for _ in 0..500 {
            let out = coupler.process_one(0.0);
            if out.abs() > 1e-6 {
                has_output = true;
                break;
            }
        }
        assert!(
            has_output,
            "Resonators should ring after impulse excitation"
        );
    }

    #[test]
    fn test_active_mask_suppresses_resonance() {
        let sr = 44100.0;
        let mut coupler = StringCoupler::new(sr);

        // Mark all strings as active
        for i in 0..NUM_STRINGS {
            coupler.set_active(i, true);
        }

        // Feed signal — all resonators bypassed, output near zero
        coupler.process_one(1.0);
        let mut max_output = 0.0f32;
        for _ in 0..500 {
            let out = coupler.process_one(0.0);
            max_output = max_output.max(out.abs());
        }
        assert!(
            max_output < 1e-10,
            "Active strings should not produce sympathetic output, got {}",
            max_output
        );
    }

    #[test]
    fn test_resonance_decays() {
        let sr = 44100.0;
        let mut coupler = StringCoupler::new(sr);

        // Feed impulse
        coupler.process_one(1.0);

        // Get early energy
        let mut early_energy = 0.0f32;
        for _ in 0..500 {
            let out = coupler.process_one(0.0);
            early_energy += out * out;
        }

        // Get late energy (should be lower due to decay)
        let mut late_energy = 0.0f32;
        for _ in 0..500 {
            let out = coupler.process_one(0.0);
            late_energy += out * out;
        }

        assert!(
            late_energy < early_energy,
            "Resonance should decay over time: early={}, late={}",
            early_energy,
            late_energy
        );
    }

    #[test]
    fn test_dsp_node_block_processing() {
        let sr = 44100.0;
        let mut coupler = StringCoupler::new(sr);

        // Process an impulse through block interface
        let input = [1.0f32, 0.0, 0.0, 0.0];
        let input_slices: Vec<&[f32]> = vec![&input];
        let mut output = [0.0f32; 4];
        let mut out_slices: Vec<&mut [f32]> = vec![&mut output];
        coupler.process_block(&input_slices, &mut out_slices);

        // Verify interface correctness
        assert_eq!(coupler.name(), "string_coupler");
        assert_eq!(coupler.num_inputs(), 1);
        assert_eq!(coupler.num_outputs(), 1);
    }

    #[test]
    fn test_params() {
        let sr = 44100.0;
        let mut coupler = StringCoupler::new(sr);

        coupler.set_param("coupling", 0.01);
        assert_eq!(coupler.get_param("coupling"), Some(0.01));

        coupler.set_param("mix", 0.5);
        assert_eq!(coupler.get_param("mix"), Some(0.5));

        // Clamping
        coupler.set_param("coupling", 0.5);
        assert_eq!(coupler.get_param("coupling"), Some(0.1));

        assert_eq!(coupler.get_param("nonexistent"), None);
    }

    #[test]
    fn test_partial_active_mask() {
        let sr = 44100.0;
        let mut coupler_full = StringCoupler::new(sr);
        let mut coupler_partial = StringCoupler::new(sr);

        // Partial: only first 3 strings active
        for i in 0..3 {
            coupler_partial.set_active(i, true);
        }

        // Feed same impulse to both
        coupler_full.process_one(1.0);
        coupler_partial.process_one(1.0);

        // Partial should have less output (only 3 resonators active)
        let mut energy_full = 0.0f32;
        let mut energy_partial = 0.0f32;
        for _ in 0..500 {
            let out_full = coupler_full.process_one(0.0);
            let out_partial = coupler_partial.process_one(0.0);
            energy_full += out_full * out_full;
            energy_partial += out_partial * out_partial;
        }

        assert!(
            energy_partial < energy_full,
            "Partial active mask should produce less sympathetic energy"
        );
    }
}
