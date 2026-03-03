use crate::dsp::graph::node::NodeId;

/// An edge in the graph for scheduling purposes.
#[derive(Debug, Clone)]
pub struct ScheduleEdge {
    pub from: NodeId,
    pub to: NodeId,
    pub is_feedback: bool,
}

/// Result of scheduling: execution order + which edges are feedback (delayed).
#[derive(Debug)]
pub struct Schedule {
    /// Topologically sorted node execution order.
    pub order: Vec<NodeId>,
    /// Indices of edges that are feedback (should be ignored for ordering).
    pub feedback_edge_indices: Vec<usize>,
}

/// Build a topological execution order from edges and node count.
///
/// Feedback edges (marked `is_feedback`) are excluded from the DAG before sorting.
/// If any cycle remains after removing feedback edges, returns an error.
pub fn build_schedule(
    num_nodes: usize,
    edges: &[ScheduleEdge],
    active_nodes: &[NodeId],
) -> Result<Schedule, String> {
    // Separate feedback edges
    let mut feedback_indices = Vec::new();
    let mut dag_edges: Vec<(NodeId, NodeId)> = Vec::new();

    for (i, edge) in edges.iter().enumerate() {
        if edge.is_feedback {
            feedback_indices.push(i);
        } else {
            dag_edges.push((edge.from, edge.to));
        }
    }

    // Build adjacency list and in-degree count (only for active nodes)
    let active_set: std::collections::HashSet<NodeId> = active_nodes.iter().copied().collect();
    let mut adj: Vec<Vec<NodeId>> = vec![Vec::new(); num_nodes];
    let mut in_degree: Vec<usize> = vec![0; num_nodes];

    for &(from, to) in &dag_edges {
        if active_set.contains(&from) && active_set.contains(&to) {
            adj[from].push(to);
            in_degree[to] += 1;
        }
    }

    // Kahn's algorithm
    let mut queue: std::collections::VecDeque<NodeId> = std::collections::VecDeque::new();
    for &node in active_nodes {
        if in_degree[node] == 0 {
            queue.push_back(node);
        }
    }

    let mut order = Vec::with_capacity(active_nodes.len());
    while let Some(node) = queue.pop_front() {
        order.push(node);
        for &next in &adj[node] {
            in_degree[next] -= 1;
            if in_degree[next] == 0 {
                queue.push_back(next);
            }
        }
    }

    if order.len() != active_nodes.len() {
        // Find the cycle for a useful error message
        let in_cycle: Vec<NodeId> = active_nodes
            .iter()
            .filter(|n| !order.contains(n))
            .copied()
            .collect();
        return Err(format!(
            "Graph contains a cycle without FeedbackDelay among nodes: {:?}. \
             Add a `feedback` edge to break the loop.",
            in_cycle
        ));
    }

    Ok(Schedule {
        order,
        feedback_edge_indices: feedback_indices,
    })
}

/// Detect cycles using DFS. Returns true if a cycle exists in the non-feedback edges.
pub fn has_cycle(num_nodes: usize, edges: &[ScheduleEdge], active_nodes: &[NodeId]) -> bool {
    let active_set: std::collections::HashSet<NodeId> = active_nodes.iter().copied().collect();
    let mut adj: Vec<Vec<NodeId>> = vec![Vec::new(); num_nodes];

    for edge in edges {
        if !edge.is_feedback && active_set.contains(&edge.from) && active_set.contains(&edge.to) {
            adj[edge.from].push(edge.to);
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Color {
        White,
        Gray,
        Black,
    }

    let mut color = vec![Color::White; num_nodes];

    fn dfs(node: NodeId, adj: &[Vec<NodeId>], color: &mut [Color]) -> bool {
        color[node] = Color::Gray;
        for &next in &adj[node] {
            match color[next] {
                Color::Gray => return true, // back edge = cycle
                Color::White => {
                    if dfs(next, adj, color) {
                        return true;
                    }
                }
                Color::Black => {}
            }
        }
        color[node] = Color::Black;
        false
    }

    for &node in active_nodes {
        if color[node] == Color::White && dfs(node, &adj, &mut color) {
            return true;
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linear_chain_scheduling() {
        // A -> B -> C
        let edges = vec![
            ScheduleEdge { from: 0, to: 1, is_feedback: false },
            ScheduleEdge { from: 1, to: 2, is_feedback: false },
        ];
        let schedule = build_schedule(3, &edges, &[0, 1, 2]).unwrap();
        assert_eq!(schedule.order, vec![0, 1, 2]);
    }

    #[test]
    fn test_fan_out_scheduling() {
        // A -> B, A -> C, B -> D, C -> D
        let edges = vec![
            ScheduleEdge { from: 0, to: 1, is_feedback: false },
            ScheduleEdge { from: 0, to: 2, is_feedback: false },
            ScheduleEdge { from: 1, to: 3, is_feedback: false },
            ScheduleEdge { from: 2, to: 3, is_feedback: false },
        ];
        let schedule = build_schedule(4, &edges, &[0, 1, 2, 3]).unwrap();
        // 0 must be first, 3 must be last
        assert_eq!(schedule.order[0], 0);
        assert_eq!(schedule.order[3], 3);
    }

    #[test]
    fn test_cycle_detection_error() {
        // A -> B -> A (no feedback delay)
        let edges = vec![
            ScheduleEdge { from: 0, to: 1, is_feedback: false },
            ScheduleEdge { from: 1, to: 0, is_feedback: false },
        ];
        let result = build_schedule(2, &edges, &[0, 1]);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("cycle"));
    }

    #[test]
    fn test_feedback_edge_breaks_cycle() {
        // A -> B -> A, but B -> A is feedback
        let edges = vec![
            ScheduleEdge { from: 0, to: 1, is_feedback: false },
            ScheduleEdge { from: 1, to: 0, is_feedback: true },
        ];
        let schedule = build_schedule(2, &edges, &[0, 1]).unwrap();
        assert_eq!(schedule.order, vec![0, 1]);
        assert_eq!(schedule.feedback_edge_indices, vec![1]);
    }

    #[test]
    fn test_has_cycle_true() {
        let edges = vec![
            ScheduleEdge { from: 0, to: 1, is_feedback: false },
            ScheduleEdge { from: 1, to: 0, is_feedback: false },
        ];
        assert!(has_cycle(2, &edges, &[0, 1]));
    }

    #[test]
    fn test_has_cycle_false_with_feedback() {
        let edges = vec![
            ScheduleEdge { from: 0, to: 1, is_feedback: false },
            ScheduleEdge { from: 1, to: 0, is_feedback: true },
        ];
        assert!(!has_cycle(2, &edges, &[0, 1]));
    }
}
