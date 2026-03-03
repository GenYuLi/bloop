use crate::dsp::graph::node::{DspNode, NodeId, PortIndex};
use crate::dsp::graph::scheduler::{self, ScheduleEdge};
use crate::sequencer::player::BLOCK_SIZE;

/// A connection between two node ports.
#[derive(Debug, Clone)]
pub struct Edge {
    pub from_node: NodeId,
    pub from_port: PortIndex,
    pub to_node: NodeId,
    pub to_port: PortIndex,
    pub is_feedback: bool,
}

/// Buffer identifier: (node_id, port_index).
type BufKey = (NodeId, PortIndex);

/// A modular DSP graph that can be compiled and executed.
pub struct DspGraph {
    nodes: Vec<Option<Box<dyn DspNode>>>,
    edges: Vec<Edge>,
    schedule: Vec<NodeId>,
    /// Per output-port buffers: keyed by (node_id, port_index)
    buffers: std::collections::HashMap<BufKey, Vec<f32>>,
    output_node: Option<NodeId>,
    sample_rate: f32,
    compiled: bool,
}

impl DspGraph {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            schedule: Vec::new(),
            buffers: std::collections::HashMap::new(),
            output_node: None,
            sample_rate,
            compiled: false,
        }
    }

    /// Add a node to the graph. Returns its NodeId.
    pub fn add_node(&mut self, mut node: Box<dyn DspNode>) -> NodeId {
        node.set_sample_rate(self.sample_rate);
        let id = self.nodes.len();
        self.nodes.push(Some(node));
        self.compiled = false;
        id
    }

    /// Connect an output port to an input port.
    pub fn connect(
        &mut self,
        from_node: NodeId,
        from_port: PortIndex,
        to_node: NodeId,
        to_port: PortIndex,
    ) {
        self.edges.push(Edge {
            from_node,
            from_port,
            to_node,
            to_port,
            is_feedback: false,
        });
        self.compiled = false;
    }

    /// Connect with a feedback edge (breaks cycles).
    pub fn connect_feedback(
        &mut self,
        from_node: NodeId,
        from_port: PortIndex,
        to_node: NodeId,
        to_port: PortIndex,
    ) {
        self.edges.push(Edge {
            from_node,
            from_port,
            to_node,
            to_port,
            is_feedback: true,
        });
        self.compiled = false;
    }

    /// Set which node's output[0] is the final graph output.
    pub fn set_output(&mut self, node_id: NodeId) {
        self.output_node = Some(node_id);
    }

    /// Compile the graph: run scheduler to produce execution order + allocate buffers.
    pub fn compile(&mut self) -> Result<(), String> {
        let active_nodes: Vec<NodeId> = (0..self.nodes.len())
            .filter(|i| self.nodes[*i].is_some())
            .collect();

        let sched_edges: Vec<ScheduleEdge> = self
            .edges
            .iter()
            .map(|e| ScheduleEdge {
                from: e.from_node,
                to: e.to_node,
                is_feedback: e.is_feedback,
            })
            .collect();

        let schedule = scheduler::build_schedule(self.nodes.len(), &sched_edges, &active_nodes)?;
        self.schedule = schedule.order;

        // Allocate output buffers for each node's output ports
        self.buffers.clear();
        for &node_id in &self.schedule {
            if let Some(ref node) = self.nodes[node_id] {
                for port in 0..node.num_outputs() {
                    self.buffers
                        .insert((node_id, port), vec![0.0; BLOCK_SIZE]);
                }
            }
        }

        self.compiled = true;
        Ok(())
    }

    /// Process a block of audio, writing the output node's result to `output`.
    pub fn process_block(&mut self, output: &mut [f32]) {
        if !self.compiled || self.schedule.is_empty() {
            output.fill(0.0);
            return;
        }

        let block_len = output.len().min(BLOCK_SIZE);

        // Zero all buffers
        for buf in self.buffers.values_mut() {
            buf[..block_len].fill(0.0);
        }

        // Execute nodes in schedule order
        for idx in 0..self.schedule.len() {
            let node_id = self.schedule[idx];

            // Gather input data for this node
            let num_inputs = match &self.nodes[node_id] {
                Some(n) => n.num_inputs(),
                None => continue,
            };
            let num_outputs = match &self.nodes[node_id] {
                Some(n) => n.num_outputs(),
                None => continue,
            };

            // Build input buffers by summing all edges targeting each input port
            let mut input_bufs: Vec<Vec<f32>> = (0..num_inputs)
                .map(|_| vec![0.0; block_len])
                .collect();

            for edge in &self.edges {
                if edge.to_node == node_id
                    && edge.to_port < input_bufs.len()
                    && let Some(src_buf) = self.buffers.get(&(edge.from_node, edge.from_port))
                {
                    for i in 0..block_len {
                        input_bufs[edge.to_port][i] += src_buf[i];
                    }
                }
            }

            // Take the node out to avoid borrow conflicts
            let mut node = self.nodes[node_id].take().unwrap();

            // Build slice refs
            let input_slices: Vec<&[f32]> =
                input_bufs.iter().map(|b| &b[..block_len]).collect();

            // Collect output buffers for this node
            let mut output_data: Vec<Vec<f32>> = (0..num_outputs)
                .map(|_| vec![0.0; block_len])
                .collect();
            let mut output_slices: Vec<&mut [f32]> = output_data
                .iter_mut()
                .map(|b| &mut b[..block_len])
                .collect();

            node.process_block(&input_slices, &mut output_slices);

            // Write output data back to buffers
            for (port, data) in output_data.iter().enumerate() {
                if let Some(buf) = self.buffers.get_mut(&(node_id, port)) {
                    buf[..block_len].copy_from_slice(&data[..block_len]);
                }
            }

            // Put the node back
            self.nodes[node_id] = Some(node);
        }

        // Copy output node's port 0 to output
        if let Some(out_id) = self.output_node {
            if let Some(buf) = self.buffers.get(&(out_id, 0)) {
                let len = output.len().min(buf.len());
                output[..len].copy_from_slice(&buf[..len]);
            } else {
                output.fill(0.0);
            }
        } else {
            output.fill(0.0);
        }
    }

    /// Broadcast note_on to all nodes in the graph.
    pub fn note_on(&mut self, note: u8, velocity: f32) {
        for node in self.nodes.iter_mut().flatten() {
            node.note_on(note, velocity);
        }
    }

    /// Broadcast note_off to all nodes.
    pub fn note_off(&mut self, note: u8) {
        for node in self.nodes.iter_mut().flatten() {
            node.note_off(note);
        }
    }

    /// Set sample rate on all nodes.
    pub fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        for node in self.nodes.iter_mut().flatten() {
            node.set_sample_rate(rate);
        }
    }

    /// Get node count.
    pub fn node_count(&self) -> usize {
        self.nodes.iter().filter(|n| n.is_some()).count()
    }

    /// Get edge count.
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Get the schedule order (for display).
    pub fn schedule(&self) -> &[NodeId] {
        &self.schedule
    }

    /// Get a reference to a node by id.
    pub fn node(&self, id: NodeId) -> Option<&dyn DspNode> {
        self.nodes.get(id).and_then(|n| n.as_deref())
    }

    /// Get the edges for display.
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// Get the output node id.
    pub fn output_node(&self) -> Option<NodeId> {
        self.output_node
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A simple test node that multiplies input by a constant gain.
    struct TestGainNode {
        gain: f32,
    }

    impl DspNode for TestGainNode {
        fn name(&self) -> &str { "test_gain" }
        fn num_inputs(&self) -> usize { 1 }
        fn num_outputs(&self) -> usize { 1 }
        fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
            let input = inputs.first().copied().unwrap_or(&[]);
            for (i, out) in outputs[0].iter_mut().enumerate() {
                *out = input.get(i).copied().unwrap_or(0.0) * self.gain;
            }
        }
    }

    /// A test node that outputs a constant value.
    struct TestConstNode {
        value: f32,
    }

    impl DspNode for TestConstNode {
        fn name(&self) -> &str { "test_const" }
        fn num_inputs(&self) -> usize { 0 }
        fn num_outputs(&self) -> usize { 1 }
        fn process_block(&mut self, _inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
            for out in outputs[0].iter_mut() {
                *out = self.value;
            }
        }
    }

    #[test]
    fn test_linear_chain() {
        let mut graph = DspGraph::new(44100.0);
        let src = graph.add_node(Box::new(TestConstNode { value: 1.0 }));
        let gain = graph.add_node(Box::new(TestGainNode { gain: 0.5 }));
        graph.connect(src, 0, gain, 0);
        graph.set_output(gain);
        graph.compile().unwrap();

        let mut output = [0.0f32; BLOCK_SIZE];
        graph.process_block(&mut output);
        assert!((output[0] - 0.5).abs() < 1e-6);
        assert!((output[BLOCK_SIZE - 1] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_fan_out() {
        // Const(1.0) -> Gain(0.3) -> Sum
        // Const(1.0) -> Gain(0.7) -> Sum
        // Sum should output 1.0
        struct TestSumNode;
        impl DspNode for TestSumNode {
            fn name(&self) -> &str { "test_sum" }
            fn num_inputs(&self) -> usize { 1 }  // single input, edges sum into it
            fn num_outputs(&self) -> usize { 1 }
            fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
                let input = inputs.first().copied().unwrap_or(&[]);
                for (i, out) in outputs[0].iter_mut().enumerate() {
                    *out = input.get(i).copied().unwrap_or(0.0);
                }
            }
        }

        let mut graph = DspGraph::new(44100.0);
        let src = graph.add_node(Box::new(TestConstNode { value: 1.0 }));
        let g1 = graph.add_node(Box::new(TestGainNode { gain: 0.3 }));
        let g2 = graph.add_node(Box::new(TestGainNode { gain: 0.7 }));
        let sum = graph.add_node(Box::new(TestSumNode));

        graph.connect(src, 0, g1, 0);
        graph.connect(src, 0, g2, 0);
        graph.connect(g1, 0, sum, 0);
        graph.connect(g2, 0, sum, 0);
        graph.set_output(sum);
        graph.compile().unwrap();

        let mut output = [0.0f32; BLOCK_SIZE];
        graph.process_block(&mut output);
        assert!((output[0] - 1.0).abs() < 1e-5, "expected ~1.0, got {}", output[0]);
    }

    #[test]
    fn test_empty_graph() {
        let mut graph = DspGraph::new(44100.0);
        graph.compile().unwrap();
        let mut output = [0.0f32; BLOCK_SIZE];
        graph.process_block(&mut output);
        assert_eq!(output[0], 0.0);
    }
}
