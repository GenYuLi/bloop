use crate::dsp::graph::node::{DspNode, PortIndex, SignalType};
use crate::sequencer::player::BLOCK_SIZE;

/// A one-block delay node used to break feedback loops.
///
/// On each `process_block` call, it outputs the *previous* block's data
/// and stores the current input for the next call. This introduces exactly
/// one block of latency (BLOCK_SIZE samples).
pub struct FeedbackDelay {
    buffer: [f32; BLOCK_SIZE],
    decay: f32,
}

impl FeedbackDelay {
    pub fn new(decay: f32) -> Self {
        Self {
            buffer: [0.0; BLOCK_SIZE],
            decay: decay.clamp(0.0, 1.0),
        }
    }
}

impl DspNode for FeedbackDelay {
    fn name(&self) -> &str {
        "feedback_delay"
    }

    fn num_inputs(&self) -> usize {
        1
    }

    fn num_outputs(&self) -> usize {
        1
    }

    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let input = inputs.first().copied().unwrap_or(&[]);
        let output = &mut outputs[0];
        let len = output.len().min(BLOCK_SIZE);

        // Output the previously stored block
        output[..len].copy_from_slice(&self.buffer[..len]);

        // Store current input for next block (with decay)
        for i in 0..len {
            self.buffer[i] = if i < input.len() {
                input[i] * self.decay
            } else {
                0.0
            };
        }
        // Zero remaining buffer
        for i in len..BLOCK_SIZE {
            self.buffer[i] = 0.0;
        }
    }

    fn process_sample(&mut self, inputs: &[f32], outputs: &mut [f32]) {
        // For sample-by-sample in feedback loops, just pass through with decay
        // (the block-level delay is the primary mechanism)
        outputs[0] = self.buffer[0];
        self.buffer[0] = inputs.first().copied().unwrap_or(0.0) * self.decay;
    }

    fn input_type(&self, _port: PortIndex) -> SignalType {
        SignalType::Audio
    }

    fn output_type(&self, _port: PortIndex) -> SignalType {
        SignalType::Audio
    }
}
