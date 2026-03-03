use crate::synth::instrument::ParamDescriptor;

pub type NodeId = usize;
pub type PortIndex = usize;

/// Whether a port carries audio-rate or control-rate signal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SignalType {
    Audio,
    Control,
}

/// The core trait for all DSP graph nodes.
///
/// Each node declares its input/output ports, processes audio in blocks or
/// sample-by-sample, and exposes tunable parameters.
pub trait DspNode: Send + Sync {
    /// Display name of this node type (e.g. "sine", "biquad_lp").
    fn name(&self) -> &str;

    /// Number of input ports.
    fn num_inputs(&self) -> usize;

    /// Number of output ports.
    fn num_outputs(&self) -> usize;

    /// Process a block of samples.
    /// `inputs[port][sample]` contains input data; `outputs[port][sample]` is filled by the node.
    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]);

    /// Process a single sample (used inside feedback loops).
    /// Default implementation delegates to process_block with length-1 slices.
    fn process_sample(&mut self, inputs: &[f32], outputs: &mut [f32]) {
        // Build temporary single-sample slices
        let input_slices: Vec<&[f32]> = inputs.iter().map(std::slice::from_ref).collect();
        let mut output_bufs: Vec<[f32; 1]> = (0..outputs.len()).map(|_| [0.0f32]).collect();
        let mut output_slices: Vec<&mut [f32]> = output_bufs
            .iter_mut()
            .map(|b| b.as_mut_slice())
            .collect();
        self.process_block(&input_slices, &mut output_slices);
        for (i, buf) in output_bufs.iter().enumerate() {
            outputs[i] = buf[0];
        }
    }

    /// Editable parameter descriptors.
    fn params(&self) -> Vec<ParamDescriptor> {
        Vec::new()
    }

    /// Set a parameter by id.
    fn set_param(&mut self, _id: &str, _value: f32) {}

    /// Get a parameter value by id.
    fn get_param(&self, _id: &str) -> Option<f32> {
        None
    }

    /// Signal type for an input port.
    fn input_type(&self, _port: PortIndex) -> SignalType {
        SignalType::Audio
    }

    /// Signal type for an output port.
    fn output_type(&self, _port: PortIndex) -> SignalType {
        SignalType::Audio
    }

    /// Trigger a note (forwarded from the graph's note_on).
    fn note_on(&mut self, _note: u8, _velocity: f32) {}

    /// Release a note.
    fn note_off(&mut self, _note: u8) {}

    /// Update the sample rate.
    fn set_sample_rate(&mut self, _rate: f32) {}
}
