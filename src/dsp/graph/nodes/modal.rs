use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::graph::node::DspNode;
use crate::synth::instrument::ParamDescriptor;

// ---------------------------------------------------------------------------
// ModalBank — parallel bandpass resonators for body/soundboard modeling
// ---------------------------------------------------------------------------

struct ModalMode {
    filter: BiquadFilter,
    freq: f32,
    q: f32,
    gain: f32,
}

pub struct ModalBank {
    modes: Vec<ModalMode>,
    sample_rate: f32,
}

impl ModalBank {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            modes: Vec::new(),
            sample_rate,
        }
    }

    /// Add a resonant mode at the given frequency.
    pub fn add_mode(&mut self, freq: f32, q: f32, gain: f32) {
        self.modes.push(ModalMode {
            filter: BiquadFilter::new(FilterType::BandPass, freq, q, self.sample_rate),
            freq,
            q,
            gain,
        });
    }

    /// Classical guitar body: warm, round, mid-focused.
    /// Based on typical Torres-style resonances.
    /// Gains are kept low — body adds subtle coloring on top of dry string signal.
    pub fn classical_guitar(sample_rate: f32) -> Self {
        let mut bank = Self::new(sample_rate);
        // Matched to old guitar.rs BodyResonance: 3 filters, low gains
        // ~100Hz warmth (was 0.3 gain in old code)
        bank.add_mode(100.0, 2.0, 0.30);
        // ~250Hz wood character (was 0.25)
        bank.add_mode(250.0, 1.5, 0.25);
        // ~450Hz presence (was 0.15)
        bank.add_mode(450.0, 1.0, 0.15);
        bank
    }

    /// Dreadnought steel-string body: louder low end, slight brightness.
    /// Gains are kept low — body adds subtle coloring on top of dry string signal.
    pub fn dreadnought(sample_rate: f32) -> Self {
        let mut bank = Self::new(sample_rate);
        // Similar structure but slightly different for steel-string character
        bank.add_mode(90.0, 2.0, 0.30);
        bank.add_mode(200.0, 2.0, 0.25);
        bank.add_mode(400.0, 1.5, 0.15);
        // Extra brightness for steel strings
        bank.add_mode(900.0, 2.0, 0.05);
        bank
    }
}

impl DspNode for ModalBank {
    fn name(&self) -> &str { "modal_bank" }
    fn num_inputs(&self) -> usize { 1 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        // Zero output first
        for out in outputs[0].iter_mut() {
            *out = 0.0;
        }
        // Sum all modes in parallel
        for mode in &mut self.modes {
            for (i, out) in outputs[0].iter_mut().enumerate() {
                let x = input.get(i).copied().unwrap_or(0.0);
                *out += mode.filter.process(x) * mode.gain;
            }
        }
    }

    fn set_param(&mut self, id: &str, value: f32) {
        // Support per-mode params: freq_0, q_0, gain_0, freq_1, ...
        if let Some(rest) = id.strip_prefix("freq_") {
            if let Ok(idx) = rest.parse::<usize>() {
                if let Some(mode) = self.modes.get_mut(idx) {
                    mode.freq = value;
                    mode.filter.set_params(mode.freq, mode.q, self.sample_rate);
                }
            }
        } else if let Some(rest) = id.strip_prefix("q_") {
            if let Ok(idx) = rest.parse::<usize>() {
                if let Some(mode) = self.modes.get_mut(idx) {
                    mode.q = value;
                    mode.filter.set_params(mode.freq, mode.q, self.sample_rate);
                }
            }
        } else if let Some(rest) = id.strip_prefix("gain_") {
            if let Ok(idx) = rest.parse::<usize>() {
                if let Some(mode) = self.modes.get_mut(idx) {
                    mode.gain = value;
                }
            }
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        if let Some(rest) = id.strip_prefix("freq_") {
            if let Ok(idx) = rest.parse::<usize>() {
                return self.modes.get(idx).map(|m| m.freq);
            }
        } else if let Some(rest) = id.strip_prefix("q_") {
            if let Ok(idx) = rest.parse::<usize>() {
                return self.modes.get(idx).map(|m| m.q);
            }
        } else if let Some(rest) = id.strip_prefix("gain_") {
            if let Ok(idx) = rest.parse::<usize>() {
                return self.modes.get(idx).map(|m| m.gain);
            }
        } else if id == "mode_count" {
            return Some(self.modes.len() as f32);
        }
        None
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        let mut descs = vec![
            ParamDescriptor {
                id: "mode_count", name: "Mode Count",
                min: 0.0, max: 16.0, default: 7.0,
                value: self.modes.len() as f32,
                unit: "", step: 1.0,
            },
        ];
        // We only expose a summary; per-mode params are set programmatically
        if let Some(first) = self.modes.first() {
            descs.push(ParamDescriptor {
                id: "freq_0", name: "Mode 0 Freq",
                min: 20.0, max: 5000.0, default: first.freq,
                value: first.freq,
                unit: "Hz", step: 1.0,
            });
        }
        descs
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        for mode in &mut self.modes {
            mode.filter.set_params(mode.freq, mode.q, rate);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_modal_bank_produces_output() {
        let mut bank = ModalBank::classical_guitar(44100.0);
        // Feed impulse
        let mut input = vec![0.0f32; 64];
        input[0] = 1.0;
        let mut output = vec![0.0f32; 64];
        let input_slices: Vec<&[f32]> = vec![&input];
        let mut out_slice: Vec<&mut [f32]> = vec![&mut output];
        bank.process_block(&input_slices, &mut out_slice);
        // Should produce non-zero output after impulse
        let energy: f32 = out_slice[0].iter().map(|x| x * x).sum();
        assert!(energy > 1e-10, "ModalBank should produce output from impulse");
    }

    #[test]
    fn test_modal_bank_mode_count() {
        let bank = ModalBank::classical_guitar(44100.0);
        assert_eq!(bank.get_param("mode_count"), Some(3.0));
        let bank2 = ModalBank::dreadnought(44100.0);
        assert_eq!(bank2.get_param("mode_count"), Some(4.0));
    }

    #[test]
    fn test_modal_bank_impulse_has_resonant_peaks() {
        // Feed an impulse through classical guitar body and verify it rings
        let mut bank = ModalBank::classical_guitar(44100.0);
        let block_size = 512;
        let mut input = vec![0.0f32; block_size];
        input[0] = 1.0;
        let mut output = vec![0.0f32; block_size];
        let input_slices: Vec<&[f32]> = vec![&input];
        let mut out_slice: Vec<&mut [f32]> = vec![&mut output];
        bank.process_block(&input_slices, &mut out_slice);

        // The tail should still have energy (resonances ring)
        let tail_energy: f32 = out_slice[0][256..].iter().map(|x| x * x).sum();
        assert!(tail_energy > 1e-12, "Modal resonances should ring in the tail");
    }
}
