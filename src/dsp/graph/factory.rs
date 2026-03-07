use std::collections::HashMap;

use crate::dsp::graph::feedback::FeedbackDelay;
use crate::dsp::graph::node::DspNode;
use crate::dsp::graph::nodes::control::{InputNode, LfoNode};
use crate::dsp::graph::nodes::modal::ModalBank;
use crate::dsp::graph::nodes::string_coupler::StringCoupler;
use crate::dsp::graph::nodes::processors::{
    AllpassNode, BiquadNode, ChorusNode, DelayLineNode, DispersionAllpass, DistortionNode,
    FrictionModelNode, KsAverageNode, OnePoleNode, ReverbNode,
};
use crate::dsp::graph::nodes::sources::{
    AdsrNode, ExpDecayNode, OscillatorNode, PinkNoiseNode, WhiteNoiseNode,
};
use crate::dsp::graph::nodes::utility::{GainNode, MixerNode, MultiplyNode};

/// Create a node by type name with optional parameters.
///
/// Used by the DSL parser and TUI to instantiate nodes from string descriptions.
pub fn create_node(
    name: &str,
    params: &HashMap<String, f32>,
    sample_rate: f32,
) -> Result<Box<dyn DspNode>, String> {
    let node: Box<dyn DspNode> = match name {
        // Source nodes
        "white_noise" => Box::new(WhiteNoiseNode::new()),
        "pink_noise" => Box::new(PinkNoiseNode::new()),
        "sine" => Box::new(OscillatorNode::sine(sample_rate)),
        "saw" => Box::new(OscillatorNode::saw(sample_rate)),
        "square" => Box::new(OscillatorNode::square(sample_rate)),
        "triangle" => Box::new(OscillatorNode::triangle(sample_rate)),
        "adsr" => {
            let a = params.get("attack").copied().unwrap_or(0.01);
            let d = params.get("decay").copied().unwrap_or(0.1);
            let s = params.get("sustain").copied().unwrap_or(0.7);
            let r = params.get("release").copied().unwrap_or(0.3);
            Box::new(AdsrNode::new(a, d, s, r, sample_rate))
        }
        "exp_decay" => {
            let rate = params.get("decay_rate").copied().unwrap_or(5.0);
            Box::new(ExpDecayNode::new(rate, sample_rate))
        }

        // Processor nodes
        "delay_line" => {
            let samples = params.get("delay_samples").copied().unwrap_or(100.0) as usize;
            Box::new(DelayLineNode::new(samples))
        }
        "one_pole" => {
            let coeff = params.get("coeff").copied().unwrap_or(0.5);
            Box::new(OnePoleNode::new(coeff))
        }
        "biquad_lp" => {
            let cutoff = params.get("cutoff").copied().unwrap_or(1000.0);
            let q = params.get("q").copied().unwrap_or(0.707);
            Box::new(BiquadNode::low_pass(cutoff, q, sample_rate))
        }
        "biquad_hp" => {
            let cutoff = params.get("cutoff").copied().unwrap_or(1000.0);
            let q = params.get("q").copied().unwrap_or(0.707);
            Box::new(BiquadNode::high_pass(cutoff, q, sample_rate))
        }
        "biquad_bp" => {
            let cutoff = params.get("cutoff").copied().unwrap_or(1000.0);
            let q = params.get("q").copied().unwrap_or(1.0);
            Box::new(BiquadNode::band_pass(cutoff, q, sample_rate))
        }
        "allpass" => {
            let coeff = params.get("coeff").copied().unwrap_or(-0.5);
            Box::new(AllpassNode::new(coeff))
        }
        "ks_average" => {
            let blend = params.get("blend").copied().unwrap_or(0.5);
            Box::new(KsAverageNode::new(blend))
        }
        "distortion" => {
            let drive = params.get("drive").copied().unwrap_or(5.0);
            let tone = params.get("tone").copied().unwrap_or(0.5);
            let mix = params.get("mix").copied().unwrap_or(1.0);
            Box::new(DistortionNode::new(drive, tone, mix))
        }
        "chorus" => {
            let rate = params.get("rate").copied().unwrap_or(1.5);
            let depth = params.get("depth").copied().unwrap_or(2.0);
            let mix = params.get("mix").copied().unwrap_or(0.5);
            Box::new(ChorusNode::new(rate, depth, mix, sample_rate))
        }
        "reverb" => {
            let decay = params.get("decay").copied().unwrap_or(1.5);
            let mix = params.get("mix").copied().unwrap_or(0.3);
            Box::new(ReverbNode::new(decay, mix, sample_rate))
        }
        "friction_model" => {
            let a = params.get("friction_a").copied().unwrap_or(50.0);
            Box::new(FrictionModelNode::new(a))
        }
        "dispersion_allpass" => {
            let stages = params.get("stages").copied().unwrap_or(4.0) as usize;
            let coeff = params.get("coeff").copied().unwrap_or(-0.3);
            Box::new(DispersionAllpass::new(stages, coeff))
        }
        "modal_bank" => Box::new(ModalBank::new(sample_rate)),
        "string_coupler" => {
            let coupling = params.get("coupling").copied().unwrap_or(0.003);
            let mix = params.get("mix").copied().unwrap_or(0.15);
            let mut sc = StringCoupler::new(sample_rate);
            sc.set_param("coupling", coupling);
            sc.set_param("mix", mix);
            Box::new(sc)
        }

        // Control nodes
        "lfo" => {
            let rate = params.get("rate").copied().unwrap_or(1.0);
            let depth = params.get("depth").copied().unwrap_or(0.5);
            let center = params.get("center").copied().unwrap_or(0.0);
            Box::new(LfoNode::new(rate, depth, center, sample_rate))
        }
        "input" => Box::new(InputNode::new()),

        // Utility nodes
        "gain" => {
            let level = params.get("level").copied().unwrap_or(1.0);
            Box::new(GainNode::new(level))
        }
        "multiply" => Box::new(MultiplyNode::new()),
        "mixer" => {
            let n = params.get("num_inputs").copied().unwrap_or(2.0) as usize;
            Box::new(MixerNode::new(n))
        }

        // Feedback
        "feedback_delay" => {
            let decay = params.get("decay").copied().unwrap_or(0.99);
            Box::new(FeedbackDelay::new(decay))
        }

        _ => return Err(format!("Unknown node type: '{}'", name)),
    };

    // Apply any extra params not consumed by the constructor
    // (This allows the DSL to set params that weren't constructor args)
    let mut node = node;
    for (key, &value) in params {
        node.set_param(key, value);
    }

    Ok(node)
}

/// List all known node type names.
pub fn known_node_types() -> &'static [&'static str] {
    &[
        "white_noise",
        "pink_noise",
        "sine",
        "saw",
        "square",
        "triangle",
        "adsr",
        "exp_decay",
        "delay_line",
        "one_pole",
        "biquad_lp",
        "biquad_hp",
        "biquad_bp",
        "allpass",
        "ks_average",
        "distortion",
        "chorus",
        "reverb",
        "friction_model",
        "lfo",
        "input",
        "gain",
        "multiply",
        "mixer",
        "feedback_delay",
        "dispersion_allpass",
        "modal_bank",
        "string_coupler",
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_all_node_types() {
        let params = HashMap::new();
        for &name in known_node_types() {
            let result = create_node(name, &params, 44100.0);
            assert!(result.is_ok(), "Failed to create node '{}': {}", name, result.err().unwrap_or_default());
        }
    }

    #[test]
    fn test_unknown_node_type_error() {
        let params = HashMap::new();
        let result = create_node("nonexistent", &params, 44100.0);
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(err.contains("Unknown node type"));
    }
}
