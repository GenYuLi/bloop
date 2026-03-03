use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Widget};

use crate::sequencer::track::InstrumentType;
use crate::tui::app::App;

/// Graph view — displays the DSP graph topology for the selected track.
pub struct GraphView<'a> {
    app: &'a App,
}

impl<'a> GraphView<'a> {
    pub fn new(app: &'a App) -> Self {
        Self { app }
    }
}

impl<'a> Widget for GraphView<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = Block::default()
            .title(" Graph View [5] ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Magenta));
        let inner = block.inner(area);
        block.render(area, buf);

        let track = match self.app.current_track() {
            Some(t) => t,
            None => {
                let msg = Paragraph::new("No track selected");
                msg.render(inner, buf);
                return;
            }
        };

        let def = match &track.instrument {
            InstrumentType::Graph(def) => def,
            _ => {
                let lines = vec![
                    Line::from(Span::styled(
                        format!("Track: {}", track.name),
                        Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                    )),
                    Line::from(""),
                    Line::from(Span::styled(
                        "Not a graph instrument.",
                        Style::default().fg(Color::DarkGray),
                    )),
                    Line::from(Span::styled(
                        "Graph view is for instruments defined with 'instrument { }' blocks.",
                        Style::default().fg(Color::DarkGray),
                    )),
                ];
                Paragraph::new(lines).render(inner, buf);
                return;
            }
        };

        let header_style = Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD);
        let node_style = Style::default().fg(Color::Green);
        let edge_style = Style::default().fg(Color::Yellow);
        let output_style = Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD);
        let dim_style = Style::default().fg(Color::DarkGray);

        let mut lines = Vec::new();

        // Header
        lines.push(Line::from(vec![
            Span::styled("Instrument: ", dim_style),
            Span::styled(&def.name, header_style),
            Span::styled(
                format!("  ({} nodes, {} edges)", def.node_defs.len(), def.edges.len() + def.feedback_edges.len()),
                dim_style,
            ),
        ]));
        lines.push(Line::from(""));

        // Nodes section
        lines.push(Line::from(Span::styled("Nodes:", header_style)));
        for node in &def.node_defs {
            let is_output = node.id == def.output_node;
            let style = if is_output { output_style } else { node_style };
            let suffix = if is_output { " (output)" } else { "" };

            let params_str = if node.params.is_empty() {
                String::new()
            } else {
                let pairs: Vec<String> = node.params.iter()
                    .map(|(k, v)| format!("{}={}", k, v))
                    .collect();
                format!("({})", pairs.join(", "))
            };

            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::styled(format!("{:<16}", node.id), style),
                Span::styled(format!(" = {}", node.node_type), dim_style),
                Span::styled(params_str, dim_style),
                Span::styled(suffix, output_style),
            ]));
        }

        lines.push(Line::from(""));

        // Connections section
        lines.push(Line::from(Span::styled("Connections:", header_style)));
        for edge in &def.edges {
            let from = if edge.from_port == 0 {
                edge.from_node.clone()
            } else {
                format!("{}.{}", edge.from_node, edge.from_port)
            };
            let to = if edge.to_port == 0 {
                edge.to_node.clone()
            } else {
                format!("{}.{}", edge.to_node, edge.to_port)
            };
            lines.push(Line::from(Span::styled(
                format!("  {} -> {}", from, to),
                edge_style,
            )));
        }

        // Feedback edges
        for fb in &def.feedback_edges {
            let from = if fb.from_port == 0 {
                fb.from_node.clone()
            } else {
                format!("{}.{}", fb.from_node, fb.from_port)
            };
            let to = if fb.to_port == 0 {
                fb.to_node.clone()
            } else {
                format!("{}.{}", fb.to_node, fb.to_port)
            };
            lines.push(Line::from(Span::styled(
                format!("  {} ~> {} (feedback)", from, to),
                Style::default().fg(Color::Red),
            )));
        }

        let paragraph = Paragraph::new(lines);
        paragraph.render(inner, buf);
    }
}
