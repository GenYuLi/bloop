use std::collections::HashMap;

use crate::dsp::graph::factory;
use crate::dsp::graph::graph::DspGraph;
use crate::dsp::graph::node::NodeId;

/// A serializable definition of a node in a graph.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeDef {
    pub id: String,
    pub node_type: String,
    pub params: HashMap<String, f32>,
}

/// A serializable definition of a connection.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeDef {
    pub from_node: String,
    pub from_port: usize,
    pub to_node: String,
    pub to_port: usize,
}

/// A serializable definition of a feedback edge.
#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackEdgeDef {
    pub from_node: String,
    pub from_port: usize,
    pub to_node: String,
    pub to_port: usize,
}

/// A complete, clonable definition of a DSP graph instrument.
///
/// This can be stored in InstrumentType::Graph and used to instantiate
/// live DspGraph instances for each track.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphDefinition {
    pub name: String,
    pub node_defs: Vec<NodeDef>,
    pub edges: Vec<EdgeDef>,
    pub feedback_edges: Vec<FeedbackEdgeDef>,
    pub output_node: String,
}

impl GraphDefinition {
    /// Build a live DspGraph from this definition.
    pub fn build(&self, sample_rate: f32) -> Result<DspGraph, String> {
        let mut graph = DspGraph::new(sample_rate);
        let mut name_to_id: HashMap<String, NodeId> = HashMap::new();

        // Create nodes
        for def in &self.node_defs {
            let node = factory::create_node(&def.node_type, &def.params, sample_rate)?;
            let id = graph.add_node(node);
            name_to_id.insert(def.id.clone(), id);
        }

        // Create edges
        for edge in &self.edges {
            let from = *name_to_id
                .get(&edge.from_node)
                .ok_or_else(|| format!("Unknown node '{}' in edge", edge.from_node))?;
            let to = *name_to_id
                .get(&edge.to_node)
                .ok_or_else(|| format!("Unknown node '{}' in edge", edge.to_node))?;
            graph.connect(from, edge.from_port, to, edge.to_port);
        }

        // Create feedback edges
        for fb in &self.feedback_edges {
            let from = *name_to_id
                .get(&fb.from_node)
                .ok_or_else(|| format!("Unknown node '{}' in feedback edge", fb.from_node))?;
            let to = *name_to_id
                .get(&fb.to_node)
                .ok_or_else(|| format!("Unknown node '{}' in feedback edge", fb.to_node))?;
            graph.connect_feedback(from, fb.from_port, to, fb.to_port);
        }

        // Set output
        let output_id = *name_to_id
            .get(&self.output_node)
            .ok_or_else(|| format!("Unknown output node '{}'", self.output_node))?;
        graph.set_output(output_id);

        // Compile
        graph.compile()?;

        Ok(graph)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_simple_graph() {
        let def = GraphDefinition {
            name: "test".to_string(),
            node_defs: vec![
                NodeDef {
                    id: "osc".to_string(),
                    node_type: "sine".to_string(),
                    params: HashMap::new(),
                },
                NodeDef {
                    id: "out".to_string(),
                    node_type: "gain".to_string(),
                    params: [("level".to_string(), 0.5)].into(),
                },
            ],
            edges: vec![EdgeDef {
                from_node: "osc".to_string(),
                from_port: 0,
                to_node: "out".to_string(),
                to_port: 0,
            }],
            feedback_edges: vec![],
            output_node: "out".to_string(),
        };

        let mut graph = def.build(44100.0).unwrap();
        graph.note_on(69, 0.8); // A4
        let mut output = [0.0f32; 64];
        graph.process_block(&mut output);
        // Should produce non-zero output
        let energy: f32 = output.iter().map(|x| x * x).sum();
        assert!(energy > 0.0, "Graph should produce sound");
    }
}
