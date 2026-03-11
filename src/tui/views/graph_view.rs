use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Widget};

use crate::sequencer::track::InstrumentType;
use crate::tui::app::{App, AppMode};

// ---------------------------------------------------------------------------
// Signal chain descriptions for built-in instruments
// ---------------------------------------------------------------------------

/// A node in a signal chain diagram.
struct ChainNode {
    name: &'static str,
    detail: &'static str,
}

impl ChainNode {
    const fn new(name: &'static str, detail: &'static str) -> Self {
        Self { name, detail }
    }
}

/// A feedback loop annotation.
struct FeedbackAnnotation {
    from_idx: usize,
    to_idx: usize,
    label: &'static str,
}

/// Complete signal chain for display.
struct SignalChain {
    title: &'static str,
    nodes: Vec<ChainNode>,
    feedback: Vec<FeedbackAnnotation>,
}

fn builtin_signal_chain(inst: &InstrumentType) -> Option<SignalChain> {
    match inst {
        InstrumentType::AcousticGuitar => Some(SignalChain {
            title: "Acoustic Guitar Signal Chain",
            nodes: vec![
                ChainNode::new("Noise", "Broadband excitation"),
                ChainNode::new("KS String", "Karplus-Strong delay + LP"),
                ChainNode::new("Dispersion", "3-stage allpass (inharmonicity)"),
                ChainNode::new("Body", "ModalBank (6 modes)"),
                ChainNode::new("Coupler", "6 sympathetic resonators"),
                ChainNode::new("Output", "Gain + effects"),
            ],
            feedback: vec![FeedbackAnnotation {
                from_idx: 1,
                to_idx: 1,
                label: "KS feedback loop",
            }],
        }),
        InstrumentType::ElectricGuitar => Some(SignalChain {
            title: "Electric Guitar Signal Chain",
            nodes: vec![
                ChainNode::new("String", "KS + Dispersion + Body"),
                ChainNode::new("Pickup", "RLC circuit model"),
                ChainNode::new("Preamp", "Multi-stage tube distortion"),
                ChainNode::new("ToneStack", "Bass/Mid/Treble EQ"),
                ChainNode::new("Cabinet", "4-biquad parametric model"),
                ChainNode::new("Effects", "Delay + Reverb"),
                ChainNode::new("Output", "Stereo mix"),
            ],
            feedback: vec![],
        }),
        InstrumentType::Piano => Some(SignalChain {
            title: "Piano Signal Chain",
            nodes: vec![
                ChainNode::new("Hammer", "Noise burst (vel-dependent)"),
                ChainNode::new("String", "Commuted waveguide"),
                ChainNode::new("Scattering", "Coupled string pair"),
                ChainNode::new("Soundboard", "Spectral tilt filter"),
                ChainNode::new("Output", "Gain + damper"),
            ],
            feedback: vec![FeedbackAnnotation {
                from_idx: 2,
                to_idx: 1,
                label: "Coupled strings",
            }],
        }),
        InstrumentType::BassGuitar => Some(SignalChain {
            title: "Bass Guitar Signal Chain",
            nodes: vec![
                ChainNode::new("Excitation", "Style-dependent pluck"),
                ChainNode::new("KS String", "Low-tuned Karplus-Strong"),
                ChainNode::new("Dispersion", "3-stage allpass"),
                ChainNode::new("Body", "ModalBank (6 bass modes)"),
                ChainNode::new("Output", "Gain"),
            ],
            feedback: vec![FeedbackAnnotation {
                from_idx: 1,
                to_idx: 1,
                label: "KS feedback loop",
            }],
        }),
        InstrumentType::SynthPad => Some(SignalChain {
            title: "Synth Pad Signal Chain",
            nodes: vec![
                ChainNode::new("Unison Osc", "7 detuned saws (Supersaw)"),
                ChainNode::new("Sub Osc", "-1 octave sine/square"),
                ChainNode::new("Mix", "Main + Sub blend"),
                ChainNode::new("Filter", "LP with ADSR envelope"),
                ChainNode::new("Amp", "ADSR amplitude envelope"),
                ChainNode::new("LFO", "Mod -> cutoff/amp/pitch"),
                ChainNode::new("Stereo", "L/R voice spread"),
            ],
            feedback: vec![],
        }),
        InstrumentType::SynthLead => Some(SignalChain {
            title: "Synth Lead Signal Chain",
            nodes: vec![
                ChainNode::new("Osc 1", "Square/Saw oscillator"),
                ChainNode::new("Osc 2", "Detuned oscillator"),
                ChainNode::new("Mix", "Oscillator blend"),
                ChainNode::new("Filter", "LP with envelope"),
                ChainNode::new("Amp", "ADSR envelope"),
                ChainNode::new("Output", "Gain"),
            ],
            feedback: vec![],
        }),
        InstrumentType::SynthBass => Some(SignalChain {
            title: "Synth Bass Signal Chain",
            nodes: vec![
                ChainNode::new("Osc", "Saw oscillator"),
                ChainNode::new("Sub", "Sub-octave sine"),
                ChainNode::new("Filter", "LP with resonance"),
                ChainNode::new("Amp", "ADSR envelope"),
                ChainNode::new("Output", "Gain"),
            ],
            feedback: vec![],
        }),
        InstrumentType::SynthChip => Some(SignalChain {
            title: "Chiptune Signal Chain",
            nodes: vec![
                ChainNode::new("Pulse", "Variable-width pulse osc"),
                ChainNode::new("Arpeggio", "Fast note cycling"),
                ChainNode::new("Amp", "Hard envelope"),
                ChainNode::new("Output", "Bit-crushed"),
            ],
            feedback: vec![],
        }),
        InstrumentType::Drums => Some(SignalChain {
            title: "Drum Kit Signal Chain",
            nodes: vec![
                ChainNode::new("Trigger", "Velocity-based excitation"),
                ChainNode::new("Modal", "Multi-mode resonator"),
                ChainNode::new("Noise", "Filtered noise layer"),
                ChainNode::new("Mix", "Tonal + noise blend"),
                ChainNode::new("Output", "Gain + pan"),
            ],
            feedback: vec![],
        }),
        InstrumentType::Violin => Some(SignalChain {
            title: "Bowed String Signal Chain",
            nodes: vec![
                ChainNode::new("Bow", "Friction excitation"),
                ChainNode::new("String", "Waveguide model"),
                ChainNode::new("Body", "Resonance filter"),
                ChainNode::new("Output", "Gain"),
            ],
            feedback: vec![FeedbackAnnotation {
                from_idx: 1,
                to_idx: 0,
                label: "Bow-string interaction",
            }],
        }),
        InstrumentType::WaterDrop => Some(SignalChain {
            title: "Water Drop Signal Chain",
            nodes: vec![
                ChainNode::new("Bubble", "Minnaert resonance"),
                ChainNode::new("Impact", "Broadband burst"),
                ChainNode::new("Reverb", "Environment"),
                ChainNode::new("Output", "Gain"),
            ],
            feedback: vec![],
        }),
        InstrumentType::Guitar => Some(SignalChain {
            title: "Guitar Signal Chain",
            nodes: vec![
                ChainNode::new("Excitation", "Noise burst"),
                ChainNode::new("KS String", "Karplus-Strong"),
                ChainNode::new("Output", "Gain"),
            ],
            feedback: vec![FeedbackAnnotation {
                from_idx: 1,
                to_idx: 1,
                label: "KS feedback",
            }],
        }),
        InstrumentType::PhysPiano => Some(SignalChain {
            title: "PhysPiano Signal Chain (bloop-phys)",
            nodes: vec![
                ChainNode::new("HammerClick", "rel*.flac sample (key click)"),
                ChainNode::new("ActionNoise", "Damper thump (note_off only)"),
                ChainNode::new("HammerODE", "Hertzian contact (Velocity Verlet)"),
                ChainNode::new("DWGS String", "Delay + Thiran allpass + loss filter"),
                ChainNode::new("CoupledStrings", "Scattering matrix (dual-decay)"),
                ChainNode::new("Sympathetic", "12 pitch-class resonators (pedal)"),
                ChainNode::new("Soundboard", "12-mode modal bank (Wogram/dipole)"),
                ChainNode::new("BodyFilter", "7 kHz lowpass (cabinet warmth)"),
                ChainNode::new("Output", "Gain"),
            ],
            feedback: vec![
                FeedbackAnnotation {
                    from_idx: 3,
                    to_idx: 3,
                    label: "waveguide loop",
                },
                FeedbackAnnotation {
                    from_idx: 2,
                    to_idx: 3,
                    label: "hammer contact",
                },
                FeedbackAnnotation {
                    from_idx: 5,
                    to_idx: 5,
                    label: "resonator KS loop",
                },
            ],
        }),
        InstrumentType::SalamanderPiano(_) => Some(SignalChain {
            title: "Salamander Grand Piano Signal Chain",
            nodes: vec![
                ChainNode::new("FLAC Loader", "Lazy load + cache (note_on)"),
                ChainNode::new("Pitch Shift", "Playback rate × 2^(semitones/12)"),
                ChainNode::new("Resample", "48 kHz → output rate"),
                ChainNode::new("VoiceMix", "Polyphonic voice sum (ADSR release)"),
                ChainNode::new("HarmL", "Sympathetic resonance (sustain pedal −20 dB)"),
                ChainNode::new("Output", "Gain"),
            ],
            feedback: vec![],
        }),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// GraphView widget
// ---------------------------------------------------------------------------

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
        let is_active = self.app.mode == AppMode::GraphView;

        let block = Block::default()
            .title(" Graph View [5] ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(if is_active {
                Color::Yellow
            } else {
                Color::Magenta
            }));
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

        match &track.instrument {
            InstrumentType::Graph(def) => {
                render_graph_instrument(self.app, def, inner, buf, is_active);
            }
            other => {
                render_builtin_instrument(self.app, other, &track.name, inner, buf, is_active);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Render a user-defined Graph instrument (interactive)
// ---------------------------------------------------------------------------

fn render_graph_instrument(
    app: &App,
    def: &crate::dsp::graph::definition::GraphDefinition,
    area: Rect,
    buf: &mut Buffer,
    is_active: bool,
) {
    let header_style = Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD);
    let dim_style = Style::default().fg(Color::DarkGray);
    let node_style = Style::default().fg(Color::Green);
    let selected_style = Style::default()
        .fg(Color::Yellow)
        .add_modifier(Modifier::BOLD);
    let output_style = Style::default()
        .fg(Color::Magenta)
        .add_modifier(Modifier::BOLD);
    let edge_style = Style::default().fg(Color::Yellow);
    let fb_style = Style::default().fg(Color::Red);
    let param_style = Style::default().fg(Color::Cyan);

    let mut lines = Vec::new();

    // Header
    lines.push(Line::from(vec![
        Span::styled("Instrument: ", dim_style),
        Span::styled(&def.name, header_style),
        Span::styled(
            format!(
                "  ({} nodes, {} edges)",
                def.node_defs.len(),
                def.edges.len() + def.feedback_edges.len()
            ),
            dim_style,
        ),
    ]));
    lines.push(Line::from(""));

    // ASCII signal flow (horizontal chain based on edge order)
    let flow_line = build_flow_line(def);
    lines.push(Line::from(Span::styled("Signal Flow:", header_style)));
    lines.push(Line::from(Span::styled(flow_line, edge_style)));
    lines.push(Line::from(""));

    // Nodes list with selection cursor
    lines.push(Line::from(Span::styled("Nodes:", header_style)));
    let node_count = def.node_defs.len();
    for (i, node) in def.node_defs.iter().enumerate() {
        let is_output = node.id == def.output_node;
        let is_selected = is_active && i == app.graph_selected_node;

        let prefix = if is_selected { "> " } else { "  " };
        let name_style = if is_selected {
            selected_style
        } else if is_output {
            output_style
        } else {
            node_style
        };

        let suffix = if is_output { " (output)" } else { "" };

        let params_str = if node.params.is_empty() {
            String::new()
        } else {
            let pairs: Vec<String> = node
                .params
                .iter()
                .map(|(k, v)| format!("{}={}", k, v))
                .collect();
            format!(" ({})", pairs.join(", "))
        };

        lines.push(Line::from(vec![
            Span::styled(prefix, name_style),
            Span::styled(format!("{:<16}", node.id), name_style),
            Span::styled(format!(" : {}", node.node_type), dim_style),
            Span::styled(params_str, param_style),
            Span::styled(suffix, output_style),
        ]));

        // Show expanded params if this node is selected and expanded
        if is_selected && app.graph_expanded && !node.params.is_empty() {
            let params: Vec<(&String, &f32)> = node.params.iter().collect();
            for (pi, (key, val)) in params.iter().enumerate() {
                let is_param_selected = pi == app.graph_param_idx;
                let ppfx = if is_param_selected { "    >> " } else { "       " };
                let pstyle = if is_param_selected {
                    selected_style
                } else {
                    param_style
                };
                lines.push(Line::from(vec![
                    Span::styled(ppfx, pstyle),
                    Span::styled(format!("{}: {:.4}", key, val), pstyle),
                ]));
            }
        }
    }

    lines.push(Line::from(""));

    // Connections
    lines.push(Line::from(Span::styled("Connections:", header_style)));
    for edge in &def.edges {
        let from = format_port(&edge.from_node, edge.from_port);
        let to = format_port(&edge.to_node, edge.to_port);
        lines.push(Line::from(Span::styled(
            format!("  {} -> {}", from, to),
            edge_style,
        )));
    }
    for fb in &def.feedback_edges {
        let from = format_port(&fb.from_node, fb.from_port);
        let to = format_port(&fb.to_node, fb.to_port);
        lines.push(Line::from(Span::styled(
            format!("  {} ~> {} (feedback)", from, to),
            fb_style,
        )));
    }

    // Hint bar
    if is_active {
        lines.push(Line::from(""));
        let hint = if app.graph_expanded {
            " j/k:param  Enter:collapse  Tab:track  Esc:back"
        } else {
            " j/k:node  Enter:expand  Tab:track"
        };
        lines.push(Line::from(Span::styled(hint, dim_style)));

        // Node count indicator
        if node_count > 0 {
            lines.push(Line::from(Span::styled(
                format!(
                    " Node {}/{}",
                    app.graph_selected_node + 1,
                    node_count,
                ),
                dim_style,
            )));
        }
    }

    Paragraph::new(lines).render(area, buf);
}

fn format_port(node: &str, port: usize) -> String {
    if port == 0 {
        node.to_string()
    } else {
        format!("{}.{}", node, port)
    }
}

/// Build a simple horizontal signal flow string from edges.
fn build_flow_line(def: &crate::dsp::graph::definition::GraphDefinition) -> String {
    if def.node_defs.is_empty() {
        return "(empty)".to_string();
    }

    // Find nodes with no incoming edges (sources)
    let mut has_incoming: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for edge in &def.edges {
        has_incoming.insert(&edge.to_node);
    }

    // Simple topological ordering via BFS from sources
    let mut ordered: Vec<&str> = Vec::new();
    let mut visited: std::collections::HashSet<&str> = std::collections::HashSet::new();

    // Start with source nodes
    let mut queue: Vec<&str> = def
        .node_defs
        .iter()
        .filter(|n| !has_incoming.contains(n.id.as_str()))
        .map(|n| n.id.as_str())
        .collect();

    // BFS
    while let Some(node) = queue.first().copied() {
        queue.remove(0);
        if visited.contains(node) {
            continue;
        }
        visited.insert(node);
        ordered.push(node);

        // Add successors
        for edge in &def.edges {
            if edge.from_node == node && !visited.contains(edge.to_node.as_str()) {
                queue.push(&edge.to_node);
            }
        }
    }

    // Add any unvisited nodes (isolated or in feedback-only cycles)
    for n in &def.node_defs {
        if !visited.contains(n.id.as_str()) {
            ordered.push(&n.id);
        }
    }

    // Format: [node1] -> [node2] -> ...
    let parts: Vec<String> = ordered.iter().map(|n| format!("[{}]", n)).collect();
    if parts.len() <= 1 {
        parts.join("")
    } else {
        parts.join(" -> ")
    }
}

// ---------------------------------------------------------------------------
// Render a built-in instrument signal chain (read-only, informative)
// ---------------------------------------------------------------------------

fn render_builtin_instrument(
    app: &App,
    inst: &InstrumentType,
    track_name: &str,
    area: Rect,
    buf: &mut Buffer,
    is_active: bool,
) {
    let header_style = Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD);
    let dim_style = Style::default().fg(Color::DarkGray);
    let node_style = Style::default().fg(Color::Green);
    let selected_style = Style::default()
        .fg(Color::Yellow)
        .add_modifier(Modifier::BOLD);
    let arrow_style = Style::default().fg(Color::Yellow);
    let fb_style = Style::default().fg(Color::Red);
    let detail_style = Style::default().fg(Color::DarkGray);

    let mut lines = Vec::new();

    lines.push(Line::from(vec![
        Span::styled("Track: ", dim_style),
        Span::styled(
            track_name,
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
    ]));

    let chain = builtin_signal_chain(inst);

    match chain {
        Some(chain) => {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(chain.title, header_style)));
            lines.push(Line::from(""));

            // Horizontal flow line
            let flow: Vec<String> = chain.nodes.iter().map(|n| format!("[{}]", n.name)).collect();
            let flow_str = flow.join(" -> ");
            lines.push(Line::from(Span::styled(format!("  {}", flow_str), arrow_style)));
            lines.push(Line::from(""));

            // Feedback annotations
            for fb in &chain.feedback {
                let from = chain.nodes.get(fb.from_idx).map(|n| n.name).unwrap_or("?");
                let to = chain.nodes.get(fb.to_idx).map(|n| n.name).unwrap_or("?");
                let arrow = if fb.from_idx == fb.to_idx {
                    format!("  {} <~~ {} ({})", from, from, fb.label)
                } else {
                    format!("  {} <~~ {} ({})", to, from, fb.label)
                };
                lines.push(Line::from(Span::styled(arrow, fb_style)));
            }
            if !chain.feedback.is_empty() {
                lines.push(Line::from(""));
            }

            // Node details with selection
            lines.push(Line::from(Span::styled("Stages:", header_style)));
            let node_count = chain.nodes.len();
            for (i, node) in chain.nodes.iter().enumerate() {
                let is_selected = is_active && i == app.graph_selected_node;
                let prefix = if is_selected { "> " } else { "  " };
                let style = if is_selected {
                    selected_style
                } else {
                    node_style
                };

                lines.push(Line::from(vec![
                    Span::styled(prefix, style),
                    Span::styled(format!("{:<16}", node.name), style),
                    Span::styled(format!(" -- {}", node.detail), detail_style),
                ]));
            }

            // Hint bar
            if is_active {
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    " j/k:navigate  Tab:track",
                    dim_style,
                )));
                if node_count > 0 {
                    lines.push(Line::from(Span::styled(
                        format!(" Stage {}/{}", app.graph_selected_node.min(node_count - 1) + 1, node_count),
                        dim_style,
                    )));
                }
            }
        }
        None => {
            // Fallback for instruments without a defined chain
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                format!("Instrument: {:?}", inst),
                node_style,
            )));
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "No signal chain diagram available for this instrument.",
                dim_style,
            )));
            lines.push(Line::from(Span::styled(
                "Use view [4] for parameter editing.",
                dim_style,
            )));
        }
    }

    Paragraph::new(lines).render(area, buf);
}

/// Return the number of stages in a built-in instrument's signal chain.
/// Used by input.rs to bound cursor navigation.
pub fn builtin_stage_count(inst: &InstrumentType) -> usize {
    builtin_signal_chain(inst)
        .map(|c| c.nodes.len())
        .unwrap_or(0)
}
