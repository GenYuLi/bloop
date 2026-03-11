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

    /// Classical guitar body based on Wright 1996 / Hill 2004 / Caldersmith 1995.
    /// 13-mode model covering the full body response including upper resonances
    /// that give classical guitars their characteristic warmth and presence.
    pub fn classical_guitar(sample_rate: f32) -> Self {
        let mut bank = Self::new(sample_rate);
        // Helmholtz air resonance (A0): air pulsing through soundhole — deep chest resonance
        bank.add_mode(95.0, 12.0, 1.2);
        // Top plate T(1,1)₁: lowest plate bending mode, coupled with Helmholtz (Wright 1996).
        // Measured 103–108 Hz on 10 classical guitars; Q ≈ 18–22. This is the single most
        // important resonance for bass-string warmth — A2 (110 Hz) is only 0.85 st above.
        bank.add_mode(105.0, 18.0, 0.40);
        // Top plate T(1,1)₂: upper peak of the air-plate coupled doublet
        bank.add_mode(195.0, 25.0, 1.0);
        // Third coupled mode (back plate + air secondary peak)
        bank.add_mode(230.0, 20.0, 0.6);
        // T(2,1): cross-grain bending
        bank.add_mode(350.0, 18.0, 0.45);
        // T(1,2): lengthwise second mode
        bank.add_mode(440.0, 12.0, 0.35);
        // T(3,1): higher cross-grain mode
        bank.add_mode(550.0, 15.0, 0.20);
        // T(2,2): upper body — bridge between body warmth and string brightness.
        // Gain reduced (was 0.18): at Q=10, this mode bleeds significantly into
        // H3 of C4 (785 Hz) and similar positions, over-amplifying upper harmonics.
        bank.add_mode(700.0, 10.0, 0.06);
        // T(3,2): upper plate resonance.
        // Gain reduced (was 0.12): same reason — bleeds into 700–1000 Hz harmonic range.
        bank.add_mode(900.0, 8.0, 0.03);
        // T(4,1): nasal quality, contributes to "guitar" character
        bank.add_mode(1100.0, 6.0, 0.015);
        // T(3,3): bridge/saddle resonance
        bank.add_mode(1350.0, 5.0, 0.008);
        // T(4,2): high body mode — subtle air/brightness
        bank.add_mode(1650.0, 4.0, 0.005);
        // T(5,1): highest significant body mode
        bank.add_mode(2100.0, 3.0, 0.003);
        bank
    }

    /// Piano soundboard: 12-mode model based on Bensa 2003 / Giordano 1998.
    ///
    /// A piano soundboard has many more resonant modes than a guitar body,
    /// spread across a wider frequency range. Lower modes (T(1,1) etc.) give
    /// warmth; upper modes add "ring" and brilliance.
    pub fn piano_soundboard(sample_rate: f32) -> Self {
        let mut bank = Self::new(sample_rate);
        bank.add_mode(80.0, 3.0, 0.5);      // T(1,1) fundamental plate mode (low Q to avoid beating with bass notes)
        bank.add_mode(155.0, 7.0, 0.8);     // T(2,1)
        bank.add_mode(210.0, 6.0, 0.7);     // T(1,2)
        bank.add_mode(295.0, 5.5, 0.5);     // T(2,2)
        bank.add_mode(390.0, 5.0, 0.4);     // T(3,1)
        bank.add_mode(500.0, 4.5, 0.3);     // T(1,3)
        bank.add_mode(650.0, 4.0, 0.25);    // T(3,2)
        bank.add_mode(850.0, 3.5, 0.18);    // T(2,3)
        bank.add_mode(1100.0, 3.0, 0.12);   // T(4,1)
        bank.add_mode(1400.0, 2.5, 0.08);   // T(3,3)
        bank.add_mode(1800.0, 2.0, 0.05);   // T(4,2)
        bank.add_mode(2400.0, 1.8, 0.03);   // High-frequency overtone
        bank
    }

    /// Dreadnought steel-string body based on literature measurements.
    /// Larger body → deeper Helmholtz, stronger low-mid resonance.
    /// 12-mode model with more low-end energy and upper presence for steel strings.
    pub fn dreadnought(sample_rate: f32) -> Self {
        let mut bank = Self::new(sample_rate);
        // Deeper Helmholtz resonance (larger body cavity)
        bank.add_mode(100.0, 10.0, 1.2);
        // Top plate T(1,1)₁
        bank.add_mode(180.0, 22.0, 1.0);
        // T(1,1)₂ coupled mode
        bank.add_mode(210.0, 18.0, 0.65);
        // T(2,1): cross-grain
        bank.add_mode(320.0, 15.0, 0.5);
        // T(1,2)
        bank.add_mode(420.0, 12.0, 0.4);
        // T(3,1)
        bank.add_mode(520.0, 12.0, 0.3);
        // T(2,2): upper body warmth
        bank.add_mode(660.0, 10.0, 0.2);
        // T(3,2): presence peak — dreadnoughts are brighter here than classicals
        bank.add_mode(850.0, 8.0, 0.15);
        // T(4,1): mid-range character
        bank.add_mode(1050.0, 6.0, 0.1);
        // T(3,3): upper presence
        bank.add_mode(1300.0, 5.0, 0.06);
        // T(4,2): brilliance
        bank.add_mode(1700.0, 4.0, 0.04);
        // T(5,1): air resonance
        bank.add_mode(2200.0, 3.0, 0.02);
        bank
    }

    /// Bass guitar body: larger body, lower resonances, more low-frequency energy.
    /// Ref: Woodhouse 2004 "On the synthesis of guitar plucks"
    pub fn bass_guitar(sample_rate: f32) -> Self {
        let mut bank = Self::new(sample_rate);
        // Helmholtz resonance — deeper than guitar (larger body cavity)
        bank.add_mode(65.0, 8.0, 1.0);
        // Primary body mode — fundamental warmth
        bank.add_mode(120.0, 15.0, 0.9);
        // Coupled air-plate mode
        bank.add_mode(170.0, 12.0, 0.6);
        // Cross-grain body mode
        bank.add_mode(250.0, 10.0, 0.4);
        // Mid-body resonance
        bank.add_mode(350.0, 8.0, 0.25);
        // Upper body — less prominent in bass
        bank.add_mode(500.0, 6.0, 0.12);
        bank
    }
}

impl ModalBank {
    /// Process a single sample directly (avoids slice overhead in per-sample loops).
    #[inline]
    pub fn process_one(&mut self, input: f32) -> f32 {
        let mut out = 0.0;
        for mode in &mut self.modes {
            out += mode.filter.process(input) * mode.gain;
        }
        out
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
        assert_eq!(bank.get_param("mode_count"), Some(13.0)); // 12 original + T(1,1)₁ at 105 Hz
        let bank2 = ModalBank::dreadnought(44100.0);
        assert_eq!(bank2.get_param("mode_count"), Some(12.0));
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
