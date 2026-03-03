use crate::dsp::graph::node::{DspNode, PortIndex, SignalType};
use crate::dsp::oscillator::{Oscillator, Waveform};
use crate::synth::instrument::ParamDescriptor;

// ---------------------------------------------------------------------------
// LfoNode — Low Frequency Oscillator for modulation
// ---------------------------------------------------------------------------

pub struct LfoNode {
    osc: Oscillator,
    rate: f32,
    depth: f32,
    center: f32,
}

impl LfoNode {
    pub fn new(rate: f32, depth: f32, center: f32, sample_rate: f32) -> Self {
        Self {
            osc: Oscillator::new(Waveform::Sine, rate, sample_rate),
            rate,
            depth,
            center,
        }
    }
}

impl DspNode for LfoNode {
    fn name(&self) -> &str { "lfo" }
    fn num_inputs(&self) -> usize { 0 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, _inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        for out in outputs[0].iter_mut() {
            *out = self.center + self.osc.next_sample() * self.depth;
        }
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.osc.set_sample_rate(rate);
    }

    fn set_param(&mut self, id: &str, value: f32) {
        match id {
            "rate" => { self.rate = value; self.osc.set_frequency(value); }
            "depth" => { self.depth = value; }
            "center" => { self.center = value; }
            _ => {}
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "rate" => Some(self.rate),
            "depth" => Some(self.depth),
            "center" => Some(self.center),
            _ => None,
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor { id: "rate", name: "Rate", min: 0.01, max: 20.0, default: 1.0, value: self.rate, unit: "Hz", step: 0.1 },
            ParamDescriptor { id: "depth", name: "Depth", min: 0.0, max: 1.0, default: 0.5, value: self.depth, unit: "", step: 0.01 },
            ParamDescriptor { id: "center", name: "Center", min: -1.0, max: 1.0, default: 0.0, value: self.center, unit: "", step: 0.01 },
        ]
    }

    fn output_type(&self, _port: PortIndex) -> SignalType { SignalType::Control }
}

// ---------------------------------------------------------------------------
// InputNode — external input passthrough for SubGraph
// ---------------------------------------------------------------------------

pub struct InputNode {
    buffer: Vec<f32>,
}

impl Default for InputNode {
    fn default() -> Self { Self::new() }
}

impl InputNode {
    pub fn new() -> Self {
        Self {
            buffer: vec![0.0; 64],
        }
    }

    /// Copy external input into this node's buffer (called before graph processes).
    pub fn set_input(&mut self, data: &[f32]) {
        let len = data.len().min(self.buffer.len());
        self.buffer[..len].copy_from_slice(&data[..len]);
        for i in len..self.buffer.len() {
            self.buffer[i] = 0.0;
        }
    }
}

impl DspNode for InputNode {
    fn name(&self) -> &str { "input" }
    fn num_inputs(&self) -> usize { 0 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, _inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let len = outputs[0].len().min(self.buffer.len());
        outputs[0][..len].copy_from_slice(&self.buffer[..len]);
    }

    fn output_type(&self, _port: PortIndex) -> SignalType { SignalType::Audio }
}
