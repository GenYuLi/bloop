use crate::dsp::envelope::{Adsr, ExpDecay};
use crate::dsp::graph::node::{DspNode, PortIndex, SignalType};
use crate::dsp::noise::{NoiseGen, PinkNoise};
use crate::dsp::oscillator::{Oscillator, Waveform};
use crate::synth::instrument::{midi_to_freq, ParamDescriptor};

// ---------------------------------------------------------------------------
// WhiteNoiseNode
// ---------------------------------------------------------------------------

pub struct WhiteNoiseNode {
    noise_gen: NoiseGen,
}

impl WhiteNoiseNode {
    pub fn new() -> Self {
        Self {
            noise_gen: NoiseGen::new(42),
        }
    }
}

impl Default for WhiteNoiseNode {
    fn default() -> Self { Self::new() }
}

impl DspNode for WhiteNoiseNode {
    fn name(&self) -> &str { "white_noise" }
    fn num_inputs(&self) -> usize { 0 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, _inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        for out in outputs[0].iter_mut() {
            *out = self.noise_gen.white();
        }
    }

    fn output_type(&self, _port: PortIndex) -> SignalType { SignalType::Audio }
}

// ---------------------------------------------------------------------------
// PinkNoiseNode
// ---------------------------------------------------------------------------

pub struct PinkNoiseNode {
    pink: PinkNoise,
}

impl PinkNoiseNode {
    pub fn new() -> Self {
        Self {
            pink: PinkNoise::new(42),
        }
    }
}

impl Default for PinkNoiseNode {
    fn default() -> Self { Self::new() }
}

impl DspNode for PinkNoiseNode {
    fn name(&self) -> &str { "pink_noise" }
    fn num_inputs(&self) -> usize { 0 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, _inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        for out in outputs[0].iter_mut() {
            *out = self.pink.next_sample();
        }
    }

    fn output_type(&self, _port: PortIndex) -> SignalType { SignalType::Audio }
}

// ---------------------------------------------------------------------------
// Oscillator nodes (Sine, Saw, Square, Triangle)
// ---------------------------------------------------------------------------

pub struct OscillatorNode {
    osc: Oscillator,
    waveform_name: &'static str,
    frequency: f32,
}

impl OscillatorNode {
    fn new(waveform: Waveform, name: &'static str, sample_rate: f32) -> Self {
        Self {
            osc: Oscillator::new(waveform, 440.0, sample_rate),
            waveform_name: name,
            frequency: 440.0,
        }
    }

    pub fn sine(sample_rate: f32) -> Self {
        Self::new(Waveform::Sine, "sine", sample_rate)
    }
    pub fn saw(sample_rate: f32) -> Self {
        Self::new(Waveform::Saw, "saw", sample_rate)
    }
    pub fn square(sample_rate: f32) -> Self {
        Self::new(Waveform::Square, "square", sample_rate)
    }
    pub fn triangle(sample_rate: f32) -> Self {
        Self::new(Waveform::Triangle, "triangle", sample_rate)
    }
}

impl DspNode for OscillatorNode {
    fn name(&self) -> &str { self.waveform_name }
    fn num_inputs(&self) -> usize { 0 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, _inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        for out in outputs[0].iter_mut() {
            *out = self.osc.next_sample();
        }
    }

    fn note_on(&mut self, note: u8, _velocity: f32) {
        self.frequency = midi_to_freq(note);
        self.osc.set_frequency(self.frequency);
        self.osc.reset();
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.osc.set_sample_rate(rate);
    }

    fn set_param(&mut self, id: &str, value: f32) {
        if id == "frequency" {
            self.frequency = value;
            self.osc.set_frequency(value);
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "frequency" => Some(self.frequency),
            _ => None,
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![ParamDescriptor {
            id: "frequency",
            name: "Frequency",
            min: 20.0,
            max: 20000.0,
            default: 440.0,
            value: self.frequency,
            unit: "Hz",
            step: 1.0,
        }]
    }

    fn output_type(&self, _port: PortIndex) -> SignalType { SignalType::Audio }
}

// ---------------------------------------------------------------------------
// AdsrNode — envelope generator
// ---------------------------------------------------------------------------

pub struct AdsrNode {
    adsr: Adsr,
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    sample_rate: f32,
}

impl AdsrNode {
    pub fn new(attack: f32, decay: f32, sustain: f32, release: f32, sample_rate: f32) -> Self {
        Self {
            adsr: Adsr::new(attack, decay, sustain, release, sample_rate),
            attack,
            decay,
            sustain,
            release,
            sample_rate,
        }
    }
}

impl DspNode for AdsrNode {
    fn name(&self) -> &str { "adsr" }
    fn num_inputs(&self) -> usize { 0 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, _inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        for out in outputs[0].iter_mut() {
            *out = self.adsr.next_sample();
        }
    }

    fn note_on(&mut self, _note: u8, _velocity: f32) {
        self.adsr.trigger();
    }

    fn note_off(&mut self, _note: u8) {
        self.adsr.release();
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.adsr.set_sample_rate(rate);
    }

    fn set_param(&mut self, id: &str, value: f32) {
        match id {
            "attack" => { self.attack = value; self.adsr.attack = value; }
            "decay" => { self.decay = value; self.adsr.decay = value; }
            "sustain" => { self.sustain = value; self.adsr.sustain = value.clamp(0.0, 1.0); }
            "release" => { self.release = value; self.adsr.release = value; }
            _ => {}
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "attack" => Some(self.attack),
            "decay" => Some(self.decay),
            "sustain" => Some(self.sustain),
            "release" => Some(self.release),
            _ => None,
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor { id: "attack", name: "Attack", min: 0.001, max: 5.0, default: 0.01, value: self.attack, unit: "s", step: 0.01 },
            ParamDescriptor { id: "decay", name: "Decay", min: 0.001, max: 5.0, default: 0.1, value: self.decay, unit: "s", step: 0.01 },
            ParamDescriptor { id: "sustain", name: "Sustain", min: 0.0, max: 1.0, default: 0.7, value: self.sustain, unit: "", step: 0.01 },
            ParamDescriptor { id: "release", name: "Release", min: 0.001, max: 10.0, default: 0.3, value: self.release, unit: "s", step: 0.01 },
        ]
    }

    fn output_type(&self, _port: PortIndex) -> SignalType { SignalType::Control }
}

// ---------------------------------------------------------------------------
// ExpDecayNode — percussive envelope
// ---------------------------------------------------------------------------

pub struct ExpDecayNode {
    env: ExpDecay,
    decay_rate: f32,
}

impl ExpDecayNode {
    pub fn new(decay_rate: f32, sample_rate: f32) -> Self {
        Self {
            env: ExpDecay::new(decay_rate, sample_rate),
            decay_rate,
        }
    }
}

impl DspNode for ExpDecayNode {
    fn name(&self) -> &str { "exp_decay" }
    fn num_inputs(&self) -> usize { 0 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, _inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        for out in outputs[0].iter_mut() {
            *out = self.env.next_sample();
        }
    }

    fn note_on(&mut self, _note: u8, _velocity: f32) {
        self.env.trigger();
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.env.set_sample_rate(rate);
    }

    fn set_param(&mut self, id: &str, value: f32) {
        if id == "decay_rate" {
            self.decay_rate = value;
            self.env.decay_rate = value;
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "decay_rate" => Some(self.decay_rate),
            _ => None,
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![ParamDescriptor {
            id: "decay_rate",
            name: "Decay Rate",
            min: 0.1,
            max: 100.0,
            default: 5.0,
            value: self.decay_rate,
            unit: "",
            step: 0.1,
        }]
    }

    fn output_type(&self, _port: PortIndex) -> SignalType { SignalType::Control }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sine_node_output() {
        let mut node = OscillatorNode::sine(44100.0);
        node.set_param("frequency", 440.0);
        let mut output = [0.0f32; 64];
        let inputs: &[&[f32]] = &[];
        let out_slice: &mut [f32] = &mut output;
        let mut outputs = vec![out_slice];
        node.process_block(inputs, &mut outputs);
        // First sample of a 440Hz sine at 44100Hz should be 0 (sin(0))
        assert!(outputs[0][0].abs() < 0.01);
        // Second sample should be positive (sin(2pi*440/44100))
        assert!(outputs[0][1] > 0.0);
    }

    #[test]
    fn test_adsr_note_on_attack() {
        let mut node = AdsrNode::new(0.1, 0.1, 0.7, 0.3, 44100.0);
        node.note_on(60, 0.8);
        let mut output = [0.0f32; 64];
        let inputs: &[&[f32]] = &[];
        let out_slice: &mut [f32] = &mut output;
        let mut outputs = vec![out_slice];
        node.process_block(inputs, &mut outputs);
        // During attack, values should be increasing
        assert!(outputs[0][1] > outputs[0][0]);
        assert!(outputs[0][10] > outputs[0][1]);
    }
}
