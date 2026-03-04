use crate::dsp::delay_line::DelayLine;
use crate::dsp::effects::{Chorus, Distortion, Reverb};
use crate::dsp::filter::{AllpassFilter, BiquadFilter, FilterType, OnePole};
use crate::dsp::graph::node::DspNode;
use crate::synth::instrument::ParamDescriptor;

// ---------------------------------------------------------------------------
// DelayLineNode
// ---------------------------------------------------------------------------

pub struct DelayLineNode {
    delay: DelayLine,
    delay_samples: usize,
}

impl DelayLineNode {
    pub fn new(delay_samples: usize) -> Self {
        Self {
            delay: DelayLine::new(delay_samples),
            delay_samples,
        }
    }
}

impl DspNode for DelayLineNode {
    fn name(&self) -> &str { "delay_line" }
    fn num_inputs(&self) -> usize { 1 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        for (i, out) in outputs[0].iter_mut().enumerate() {
            let inp = input.get(i).copied().unwrap_or(0.0);
            *out = self.delay.read();
            self.delay.write(inp);
        }
    }

    fn set_param(&mut self, id: &str, value: f32) {
        if id == "delay_samples" {
            self.delay_samples = value as usize;
            self.delay = DelayLine::new(self.delay_samples);
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "delay_samples" => Some(self.delay_samples as f32),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// OnePoleNode
// ---------------------------------------------------------------------------

pub struct OnePoleNode {
    filter: OnePole,
    coeff: f32,
}

impl OnePoleNode {
    pub fn new(coeff: f32) -> Self {
        Self {
            filter: OnePole::new(coeff),
            coeff,
        }
    }
}

impl DspNode for OnePoleNode {
    fn name(&self) -> &str { "one_pole" }
    fn num_inputs(&self) -> usize { 1 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        for (i, out) in outputs[0].iter_mut().enumerate() {
            *out = self.filter.process(input.get(i).copied().unwrap_or(0.0));
        }
    }

    fn set_param(&mut self, id: &str, value: f32) {
        if id == "coeff" {
            self.coeff = value;
            self.filter.set_coeff(value);
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "coeff" => Some(self.coeff),
            _ => None,
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![ParamDescriptor {
            id: "coeff",
            name: "Coefficient",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            value: self.coeff,
            unit: "",
            step: 0.01,
        }]
    }
}

// ---------------------------------------------------------------------------
// BiquadNode (LP, HP, BP)
// ---------------------------------------------------------------------------

pub struct BiquadNode {
    filter: BiquadFilter,
    #[allow(dead_code)]
    filter_type: FilterType,
    cutoff: f32,
    q: f32,
    sample_rate: f32,
    type_name: &'static str,
}

impl BiquadNode {
    fn new(filter_type: FilterType, cutoff: f32, q: f32, sample_rate: f32, type_name: &'static str) -> Self {
        Self {
            filter: BiquadFilter::new(filter_type, cutoff, q, sample_rate),
            filter_type,
            cutoff,
            q,
            sample_rate,
            type_name,
        }
    }

    pub fn low_pass(cutoff: f32, q: f32, sample_rate: f32) -> Self {
        Self::new(FilterType::LowPass, cutoff, q, sample_rate, "biquad_lp")
    }

    pub fn high_pass(cutoff: f32, q: f32, sample_rate: f32) -> Self {
        Self::new(FilterType::HighPass, cutoff, q, sample_rate, "biquad_hp")
    }

    pub fn band_pass(cutoff: f32, q: f32, sample_rate: f32) -> Self {
        Self::new(FilterType::BandPass, cutoff, q, sample_rate, "biquad_bp")
    }
}

impl DspNode for BiquadNode {
    fn name(&self) -> &str { self.type_name }
    fn num_inputs(&self) -> usize { 1 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        for (i, out) in outputs[0].iter_mut().enumerate() {
            *out = self.filter.process(input.get(i).copied().unwrap_or(0.0));
        }
    }

    fn set_param(&mut self, id: &str, value: f32) {
        match id {
            "cutoff" => {
                self.cutoff = value;
                self.filter.set_params(self.cutoff, self.q, self.sample_rate);
            }
            "q" => {
                self.q = value;
                self.filter.set_params(self.cutoff, self.q, self.sample_rate);
            }
            _ => {}
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "cutoff" => Some(self.cutoff),
            "q" => Some(self.q),
            _ => None,
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor { id: "cutoff", name: "Cutoff", min: 20.0, max: 20000.0, default: 1000.0, value: self.cutoff, unit: "Hz", step: 10.0 },
            ParamDescriptor { id: "q", name: "Q", min: 0.1, max: 30.0, default: 0.707, value: self.q, unit: "", step: 0.1 },
        ]
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.filter.set_params(self.cutoff, self.q, rate);
    }
}

// ---------------------------------------------------------------------------
// AllpassNode
// ---------------------------------------------------------------------------

pub struct AllpassNode {
    filter: AllpassFilter,
    coeff: f32,
}

impl AllpassNode {
    pub fn new(coeff: f32) -> Self {
        Self {
            filter: AllpassFilter::new(coeff),
            coeff,
        }
    }
}

impl DspNode for AllpassNode {
    fn name(&self) -> &str { "allpass" }
    fn num_inputs(&self) -> usize { 1 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        for (i, out) in outputs[0].iter_mut().enumerate() {
            *out = self.filter.process(input.get(i).copied().unwrap_or(0.0));
        }
    }

    fn set_param(&mut self, id: &str, value: f32) {
        if id == "coeff" {
            self.coeff = value;
            self.filter.set_coeff(value);
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "coeff" => Some(self.coeff),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// KsAverageNode — Karplus-Strong style averaging filter
// ---------------------------------------------------------------------------

pub struct KsAverageNode {
    blend: f32,
    prev: f32,
}

impl KsAverageNode {
    pub fn new(blend: f32) -> Self {
        Self {
            blend: blend.clamp(0.0, 1.0),
            prev: 0.0,
        }
    }
}

impl DspNode for KsAverageNode {
    fn name(&self) -> &str { "ks_average" }
    fn num_inputs(&self) -> usize { 1 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        for (i, out) in outputs[0].iter_mut().enumerate() {
            let x = input.get(i).copied().unwrap_or(0.0);
            let y = self.blend * x + (1.0 - self.blend) * self.prev;
            self.prev = y;
            *out = y;
        }
    }

    fn set_param(&mut self, id: &str, value: f32) {
        if id == "blend" {
            self.blend = value.clamp(0.0, 1.0);
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "blend" => Some(self.blend),
            _ => None,
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![ParamDescriptor {
            id: "blend",
            name: "Blend",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            value: self.blend,
            unit: "",
            step: 0.01,
        }]
    }
}

// ---------------------------------------------------------------------------
// DistortionNode
// ---------------------------------------------------------------------------

pub struct DistortionNode {
    dist: Distortion,
    drive: f32,
    tone: f32,
    mix: f32,
}

impl DistortionNode {
    pub fn new(drive: f32, tone: f32, mix: f32) -> Self {
        Self {
            dist: Distortion::new(drive, tone, mix),
            drive,
            tone,
            mix,
        }
    }
}

impl DspNode for DistortionNode {
    fn name(&self) -> &str { "distortion" }
    fn num_inputs(&self) -> usize { 1 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        for (i, out) in outputs[0].iter_mut().enumerate() {
            *out = self.dist.process(input.get(i).copied().unwrap_or(0.0));
        }
    }

    fn set_param(&mut self, id: &str, value: f32) {
        match id {
            "drive" => { self.drive = value; self.dist.drive = value; }
            "tone" => { self.tone = value; self.dist.tone = value; }
            "mix" => { self.mix = value; self.dist.mix = value; }
            _ => {}
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "drive" => Some(self.drive),
            "tone" => Some(self.tone),
            "mix" => Some(self.mix),
            _ => None,
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor { id: "drive", name: "Drive", min: 1.0, max: 100.0, default: 5.0, value: self.drive, unit: "", step: 0.5 },
            ParamDescriptor { id: "tone", name: "Tone", min: 0.0, max: 1.0, default: 0.5, value: self.tone, unit: "", step: 0.01 },
            ParamDescriptor { id: "mix", name: "Mix", min: 0.0, max: 1.0, default: 1.0, value: self.mix, unit: "", step: 0.01 },
        ]
    }
}

// ---------------------------------------------------------------------------
// ChorusNode
// ---------------------------------------------------------------------------

pub struct ChorusNode {
    chorus: Chorus,
    rate: f32,
    depth: f32,
    mix: f32,
}

impl ChorusNode {
    pub fn new(rate: f32, depth: f32, mix: f32, sample_rate: f32) -> Self {
        Self {
            chorus: Chorus::new(rate, depth, mix, sample_rate),
            rate,
            depth,
            mix,
        }
    }
}

impl DspNode for ChorusNode {
    fn name(&self) -> &str { "chorus" }
    fn num_inputs(&self) -> usize { 1 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        for (i, out) in outputs[0].iter_mut().enumerate() {
            *out = self.chorus.process(input.get(i).copied().unwrap_or(0.0));
        }
    }

    fn set_param(&mut self, id: &str, value: f32) {
        match id {
            "rate" => { self.rate = value; self.chorus.rate = value; }
            "depth" => { self.depth = value; self.chorus.depth = value; }
            "mix" => { self.mix = value; self.chorus.mix = value; }
            _ => {}
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "rate" => Some(self.rate),
            "depth" => Some(self.depth),
            "mix" => Some(self.mix),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// ReverbNode
// ---------------------------------------------------------------------------

pub struct ReverbNode {
    reverb: Reverb,
    decay: f32,
    mix: f32,
}

impl ReverbNode {
    pub fn new(decay: f32, mix: f32, sample_rate: f32) -> Self {
        Self {
            reverb: Reverb::new(decay, mix, sample_rate),
            decay,
            mix,
        }
    }
}

impl DspNode for ReverbNode {
    fn name(&self) -> &str { "reverb" }
    fn num_inputs(&self) -> usize { 1 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        for (i, out) in outputs[0].iter_mut().enumerate() {
            *out = self.reverb.process(input.get(i).copied().unwrap_or(0.0));
        }
    }

    fn set_param(&mut self, id: &str, value: f32) {
        match id {
            "decay" => { self.decay = value; self.reverb.decay = value; }
            "mix" => { self.mix = value; self.reverb.mix = value; }
            _ => {}
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "decay" => Some(self.decay),
            "mix" => Some(self.mix),
            _ => None,
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor { id: "decay", name: "Decay", min: 0.1, max: 10.0, default: 1.5, value: self.decay, unit: "s", step: 0.1 },
            ParamDescriptor { id: "mix", name: "Mix", min: 0.0, max: 1.0, default: 0.3, value: self.mix, unit: "", step: 0.01 },
        ]
    }
}

// ---------------------------------------------------------------------------
// FrictionModelNode — bowed string friction: tanh(a * velocity)
// ---------------------------------------------------------------------------

pub struct FrictionModelNode {
    friction_a: f32,
}

impl FrictionModelNode {
    pub fn new(friction_a: f32) -> Self {
        Self { friction_a }
    }
}

impl DspNode for FrictionModelNode {
    fn name(&self) -> &str { "friction_model" }
    fn num_inputs(&self) -> usize { 1 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        for (i, out) in outputs[0].iter_mut().enumerate() {
            let v = input.get(i).copied().unwrap_or(0.0);
            *out = (self.friction_a * v).tanh();
        }
    }

    fn set_param(&mut self, id: &str, value: f32) {
        if id == "friction_a" {
            self.friction_a = value;
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "friction_a" => Some(self.friction_a),
            _ => None,
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![ParamDescriptor {
            id: "friction_a",
            name: "Friction A",
            min: 1.0,
            max: 200.0,
            default: 50.0,
            value: self.friction_a,
            unit: "",
            step: 1.0,
        }]
    }
}

// ---------------------------------------------------------------------------
// DispersionAllpass — cascaded first-order allpass for string inharmonicity
// ---------------------------------------------------------------------------

struct FirstOrderAllpass {
    coeff: f32,
    state: f32,
}

impl FirstOrderAllpass {
    fn new(coeff: f32) -> Self {
        Self { coeff, state: 0.0 }
    }
    fn process(&mut self, x: f32) -> f32 {
        let y = self.coeff * x + self.state;
        self.state = x - self.coeff * y;
        y
    }
}

pub struct DispersionAllpass {
    stages: Vec<FirstOrderAllpass>,
    num_stages: usize,
    coefficient: f32,
}

impl DispersionAllpass {
    pub fn new(num_stages: usize, coefficient: f32) -> Self {
        let coeff = coefficient.clamp(-0.99, 0.99);
        let stages = (0..num_stages).map(|_| FirstOrderAllpass::new(coeff)).collect();
        Self {
            stages,
            num_stages,
            coefficient: coeff,
        }
    }

    pub fn process_sample(&mut self, input: &[f32], output: &mut [f32]) {
        let x = input.first().copied().unwrap_or(0.0);
        let mut val = x;
        for stage in &mut self.stages {
            val = stage.process(val);
        }
        if let Some(out) = output.first_mut() {
            *out = val;
        }
    }
}

impl DspNode for DispersionAllpass {
    fn name(&self) -> &str { "dispersion_ap" }
    fn num_inputs(&self) -> usize { 1 }
    fn num_outputs(&self) -> usize { 1 }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        for (i, out) in outputs[0].iter_mut().enumerate() {
            let x = input.get(i).copied().unwrap_or(0.0);
            let mut val = x;
            for stage in &mut self.stages {
                val = stage.process(val);
            }
            *out = val;
        }
    }

    fn set_param(&mut self, id: &str, value: f32) {
        match id {
            "stages" => {
                let n = value as usize;
                self.num_stages = n;
                self.stages = (0..n).map(|_| FirstOrderAllpass::new(self.coefficient)).collect();
            }
            "coefficient" => {
                self.coefficient = value.clamp(-0.99, 0.99);
                for s in &mut self.stages {
                    s.coeff = self.coefficient;
                }
            }
            _ => {}
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "stages" => Some(self.num_stages as f32),
            "coefficient" => Some(self.coefficient),
            _ => None,
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "stages", name: "Allpass Stages",
                min: 0.0, max: 16.0, default: 4.0,
                value: self.num_stages as f32,
                unit: "", step: 1.0,
            },
            ParamDescriptor {
                id: "coefficient", name: "AP Coefficient",
                min: -0.99, max: 0.99, default: 0.5,
                value: self.coefficient,
                unit: "", step: 0.01,
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_biquad_lp_attenuates_high_freq() {
        // A low-pass at 500Hz should attenuate a very high-freq signal
        let mut node = BiquadNode::low_pass(500.0, 0.707, 44100.0);
        // Feed high-frequency square wave (alternating +1/-1)
        let input: Vec<f32> = (0..64).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }).collect();
        let mut output = vec![0.0f32; 64];
        let input_slices: Vec<&[f32]> = vec![&input];
        let mut out_slice: Vec<&mut [f32]> = vec![&mut output];
        node.process_block(&input_slices, &mut out_slice);
        // The output should have smaller amplitude than input
        let max_out = out_slice[0].iter().map(|x| x.abs()).fold(0.0f32, f32::max);
        assert!(max_out < 0.8, "LP filter should attenuate high freq, got max={}", max_out);
    }

    #[test]
    fn test_ks_average() {
        let mut node = KsAverageNode::new(0.5);
        let input = vec![1.0f32; 4];
        let mut output = vec![0.0f32; 4];
        let input_slices: Vec<&[f32]> = vec![&input];
        let mut out_slice: Vec<&mut [f32]> = vec![&mut output];
        node.process_block(&input_slices, &mut out_slice);
        // With blend=0.5, starting from prev=0:
        // y[0] = 0.5*1 + 0.5*0 = 0.5
        // y[1] = 0.5*1 + 0.5*0.5 = 0.75
        assert!((out_slice[0][0] - 0.5).abs() < 1e-6);
        assert!((out_slice[0][1] - 0.75).abs() < 1e-6);
    }
}
