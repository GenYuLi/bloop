use crate::dsp::graph::definition::GraphDefinition;
use crate::dsp::graph::graph::DspGraph;
use crate::synth::instrument::{Instrument, ParamDescriptor};

/// An Instrument backed by a modular DSP graph.
///
/// Bridges the graph system to the existing Instrument trait used by Player.
pub struct GraphInstrument {
    graph: DspGraph,
    name: String,
}

impl GraphInstrument {
    /// Build a GraphInstrument from a GraphDefinition.
    pub fn from_definition(def: &GraphDefinition, sample_rate: f32) -> Result<Self, String> {
        let graph = def.build(sample_rate)?;
        Ok(Self {
            graph,
            name: def.name.clone(),
        })
    }
}

impl Instrument for GraphInstrument {
    fn note_on(&mut self, note: u8, velocity: f32) {
        self.graph.note_on(note, velocity);
    }

    fn note_off(&mut self, note: u8) {
        self.graph.note_off(note);
    }

    fn process(&mut self) -> f32 {
        let mut buf = [0.0f32; 1];
        self.graph.process_block(&mut buf);
        buf[0]
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.graph.set_sample_rate(rate);
    }

    fn process_block(&mut self, output: &mut [f32]) {
        self.graph.process_block(output);
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        // TODO: expose graph-level params in Phase 2
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use crate::dsp::graph::definition::{EdgeDef, NodeDef};

    #[test]
    fn test_graph_instrument_plays_sound() {
        let def = GraphDefinition {
            name: "test_synth".to_string(),
            node_defs: vec![
                NodeDef {
                    id: "osc".to_string(),
                    node_type: "sine".to_string(),
                    params: HashMap::new(),
                },
                NodeDef {
                    id: "env".to_string(),
                    node_type: "adsr".to_string(),
                    params: [
                        ("attack".to_string(), 0.001),
                        ("decay".to_string(), 0.1),
                        ("sustain".to_string(), 0.5),
                        ("release".to_string(), 0.1),
                    ].into(),
                },
                NodeDef {
                    id: "amp".to_string(),
                    node_type: "multiply".to_string(),
                    params: HashMap::new(),
                },
            ],
            edges: vec![
                EdgeDef { from_node: "osc".to_string(), from_port: 0, to_node: "amp".to_string(), to_port: 0 },
                EdgeDef { from_node: "env".to_string(), from_port: 0, to_node: "amp".to_string(), to_port: 1 },
            ],
            feedback_edges: vec![],
            output_node: "amp".to_string(),
        };

        let mut inst = GraphInstrument::from_definition(&def, 44100.0).unwrap();
        inst.note_on(69, 0.8); // A4

        let mut buf = [0.0f32; 64];
        inst.process_block(&mut buf);

        let energy: f32 = buf.iter().map(|x| x * x).sum();
        assert!(energy > 0.0, "GraphInstrument should produce sound after note_on");
    }
}
