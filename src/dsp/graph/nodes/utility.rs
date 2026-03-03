use crate::dsp::graph::node::DspNode;
use crate::synth::instrument::ParamDescriptor;

// ---------------------------------------------------------------------------
// GainNode — multiply input by a constant level
// ---------------------------------------------------------------------------

pub struct GainNode {
    level: f32,
}

impl GainNode {
    pub fn new(level: f32) -> Self {
        Self { level }
    }
}

impl DspNode for GainNode {
    fn name(&self) -> &str { "gain" }
    fn num_inputs(&self) -> usize { 1 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        for (i, out) in outputs[0].iter_mut().enumerate() {
            *out = input.get(i).copied().unwrap_or(0.0) * self.level;
        }
    }

    fn set_param(&mut self, id: &str, value: f32) {
        if id == "level" {
            self.level = value;
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "level" => Some(self.level),
            _ => None,
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![ParamDescriptor {
            id: "level",
            name: "Level",
            min: 0.0,
            max: 10.0,
            default: 1.0,
            value: self.level,
            unit: "",
            step: 0.01,
        }]
    }
}

// ---------------------------------------------------------------------------
// MultiplyNode — multiply two inputs sample-by-sample (ring modulation / AM)
// ---------------------------------------------------------------------------

pub struct MultiplyNode;

impl MultiplyNode {
    pub fn new() -> Self { Self }
}

impl Default for MultiplyNode {
    fn default() -> Self { Self::new() }
}

impl DspNode for MultiplyNode {
    fn name(&self) -> &str { "multiply" }
    fn num_inputs(&self) -> usize { 2 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let a = inputs.first().copied().unwrap_or(&[]);
        let b = inputs.get(1).copied().unwrap_or(&[]);
        for (i, out) in outputs[0].iter_mut().enumerate() {
            let va = a.get(i).copied().unwrap_or(0.0);
            let vb = b.get(i).copied().unwrap_or(1.0); // default 1.0 so single input passes through
            *out = va * vb;
        }
    }
}

// ---------------------------------------------------------------------------
// MixerNode — sum all inputs
// ---------------------------------------------------------------------------

pub struct MixerNode {
    num_inputs: usize,
}

impl MixerNode {
    pub fn new(num_inputs: usize) -> Self {
        Self {
            num_inputs: num_inputs.max(1),
        }
    }
}

impl DspNode for MixerNode {
    fn name(&self) -> &str { "mixer" }
    fn num_inputs(&self) -> usize { self.num_inputs }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        outputs[0].fill(0.0);
        for input in inputs {
            for (i, out) in outputs[0].iter_mut().enumerate() {
                *out += input.get(i).copied().unwrap_or(0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gain_node() {
        let mut node = GainNode::new(0.5);
        let input = vec![1.0f32; 4];
        let mut output = vec![0.0f32; 4];
        let input_slices: Vec<&[f32]> = vec![&input];
        let mut out_slices: Vec<&mut [f32]> = vec![&mut output];
        node.process_block(&input_slices, &mut out_slices);
        assert!((out_slices[0][0] - 0.5).abs() < 1e-6);
        assert!((out_slices[0][3] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_mixer_node_sums() {
        let mut node = MixerNode::new(2);
        let a = vec![0.3f32; 4];
        let b = vec![0.7f32; 4];
        let mut output = vec![0.0f32; 4];
        let input_slices: Vec<&[f32]> = vec![&a, &b];
        let mut out_slices: Vec<&mut [f32]> = vec![&mut output];
        node.process_block(&input_slices, &mut out_slices);
        assert!((out_slices[0][0] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_multiply_node() {
        let mut node = MultiplyNode::new();
        let a = vec![2.0f32; 4];
        let b = vec![0.5f32; 4];
        let mut output = vec![0.0f32; 4];
        let input_slices: Vec<&[f32]> = vec![&a, &b];
        let mut out_slices: Vec<&mut [f32]> = vec![&mut output];
        node.process_block(&input_slices, &mut out_slices);
        assert!((out_slices[0][0] - 1.0).abs() < 1e-6);
    }
}
