use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Widget};

use crate::sequencer::track::InstrumentType;
use crate::synth::params::default_params;
use crate::tui::app::{App, AppMode};

/// Instrument parameter panel — shows editable params for the selected track.
pub struct InstrumentPanelView<'a> {
    app: &'a App,
}

impl<'a> InstrumentPanelView<'a> {
    pub fn new(app: &'a App) -> Self {
        Self { app }
    }
}

fn instrument_display_name(inst: &InstrumentType) -> String {
    match inst {
        InstrumentType::Guitar => "Guitar (Karplus-Strong)".to_string(),
        InstrumentType::AcousticGuitar => "Acoustic Guitar (Modal Synthesis)".to_string(),
        InstrumentType::KsGuitar => "KS Guitar (Karplus-Strong)".to_string(),
        InstrumentType::Piano => "Piano (Commuted Waveguide)".to_string(),
        InstrumentType::Drums => "Drum Kit (Modal Synthesis)".to_string(),
        InstrumentType::WaterDrop => "Water Drop (Minnaert)".to_string(),
        InstrumentType::Rain => "Rain (Stochastic)".to_string(),
        InstrumentType::Sampler(path) => format!("Sampler ({})", path),
        InstrumentType::AudioFile(path) => format!("Audio File ({})", path),
        InstrumentType::Wind => "Wind (Turbulent Flow)".to_string(),
        InstrumentType::LeafDrop => "Leaf Drop (Thin Plate Modal)".to_string(),
        InstrumentType::Grass => "Wind: Grass (Rustling)".to_string(),
        InstrumentType::Leaves => "Wind: Leaves (Flutter)".to_string(),
        InstrumentType::BigTree => "Wind: Big Tree (Whoosh)".to_string(),
        InstrumentType::Banyan => "Wind: Banyan (Aeolian Tones)".to_string(),
        InstrumentType::SynthLead => "Synth Lead (Square)".to_string(),
        InstrumentType::SynthBass => "Synth Bass (Saw)".to_string(),
        InstrumentType::SynthPad => "Synth Pad (Saw)".to_string(),
        InstrumentType::SynthChip => "Synth Chiptune (Square)".to_string(),
        InstrumentType::ElectricGuitar => "Electric Guitar (KS + Amp)".to_string(),
        InstrumentType::BassGuitar => "Bass Guitar (KS + Body)".to_string(),
        InstrumentType::Violin => "Bowed Strings (Waveguide)".to_string(),
        InstrumentType::Graph(def) => format!("Graph: {} ({} nodes)", def.name, def.node_defs.len()),
        InstrumentType::PhysPiano => "PhysPiano (DWGS + Hammer ODE)".to_string(),
        InstrumentType::SalamanderPiano(path) => {
            format!("Salamander Grand Piano V3 ({})", path)
        }
    }
}

impl<'a> Widget for InstrumentPanelView<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let is_active = self.app.mode == AppMode::InstrumentPanel;

        let block = Block::default()
            .title(" Instrument ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(if is_active {
                Color::Yellow
            } else {
                Color::Cyan
            }));
        let inner = block.inner(area);
        block.render(area, buf);

        let track = match self.app.current_track() {
            Some(t) => t,
            None => return,
        };

        let inst_name = instrument_display_name(&track.instrument);

        let mut lines = vec![
            Line::from(vec![
                Span::styled("Track: ", Style::default().fg(Color::Gray)),
                Span::styled(
                    &track.name,
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(vec![
                Span::styled("Instrument: ", Style::default().fg(Color::Gray)),
                Span::styled(&inst_name, Style::default().fg(Color::Green)),
            ]),
            Line::from(vec![
                Span::styled("Volume: ", Style::default().fg(Color::Gray)),
                Span::styled(
                    format!("{:.0}%", track.volume * 100.0),
                    Style::default().fg(Color::Yellow),
                ),
            ]),
            Line::from(vec![
                Span::styled("Notes: ", Style::default().fg(Color::Gray)),
                Span::styled(
                    format!("{}", track.note_count()),
                    Style::default().fg(Color::White),
                ),
            ]),
            Line::from(""),
            Line::from(Span::styled(
                "Parameters",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::UNDERLINED),
            )),
        ];

        // Get parameter descriptors and merge with track overrides
        let descs = default_params(&track.instrument);

        if descs.is_empty() {
            lines.push(Line::from(Span::styled(
                "  (no editable parameters)",
                Style::default().fg(Color::DarkGray),
            )));
        } else {
            let bar_width = (inner.width as usize).saturating_sub(40).max(10);

            for (i, desc) in descs.iter().enumerate() {
                let current_val = track
                    .instrument_params
                    .get(desc.id)
                    .copied()
                    .unwrap_or(desc.default);

                let is_selected = is_active && i == self.app.selected_param;
                let is_modified = track.instrument_params.contains_key(desc.id);

                // Build the progress bar
                let ratio = if (desc.max - desc.min).abs() > f32::EPSILON {
                    ((current_val - desc.min) / (desc.max - desc.min)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let filled = (ratio * bar_width as f32) as usize;
                let empty = bar_width - filled;
                let bar = format!(
                    "[{}{}]",
                    "=".repeat(filled),
                    "-".repeat(empty),
                );

                // Format value with appropriate precision
                let val_str = if desc.step < 0.001 {
                    format!("{:.5}", current_val)
                } else if desc.step < 0.1 {
                    format!("{:.4}", current_val)
                } else {
                    format!("{:.2}", current_val)
                };

                let unit_str = if desc.unit.is_empty() {
                    String::new()
                } else {
                    format!(" {}", desc.unit)
                };

                let prefix = if is_selected { "> " } else { "  " };
                let name_style = if is_selected {
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD)
                } else if is_modified {
                    Style::default().fg(Color::White)
                } else {
                    Style::default().fg(Color::Gray)
                };
                let bar_style = if is_selected {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default().fg(Color::DarkGray)
                };
                let val_style = if is_modified {
                    Style::default().fg(Color::Cyan)
                } else {
                    Style::default().fg(Color::White)
                };

                lines.push(Line::from(vec![
                    Span::styled(prefix, name_style),
                    Span::styled(format!("{:<18}", desc.name), name_style),
                    Span::styled(format!("{:>8}{}", val_str, unit_str), val_style),
                    Span::raw("  "),
                    Span::styled(bar, bar_style),
                ]));
            }
        }

        // Show hint at bottom if active
        if is_active {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                " j/k:select  h/l:adjust  H/L:10x  r:reset  p:preview  Tab:track  Ctrl+S:save",
                Style::default().fg(Color::DarkGray),
            )));
        }

        let paragraph = Paragraph::new(lines);
        paragraph.render(inner, buf);
    }
}
