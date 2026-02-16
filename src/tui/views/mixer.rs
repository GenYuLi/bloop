use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Borders, Widget};

use crate::tui::app::App;

/// Mixer view — vertical volume faders for each track.
pub struct MixerView<'a> {
    app: &'a App,
}

impl<'a> MixerView<'a> {
    pub fn new(app: &'a App) -> Self {
        Self { app }
    }
}

impl<'a> Widget for MixerView<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = Block::default()
            .title(" Mixer ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));
        let inner = block.inner(area);
        block.render(area, buf);

        if inner.height < 5 || inner.width < 10 || self.app.song.tracks.is_empty() {
            return;
        }

        let fader_width = 6u16;
        let max_faders = (inner.width / (fader_width + 2)) as usize;

        for (i, track) in self.app.song.tracks.iter().take(max_faders).enumerate() {
            let x = inner.x + (i as u16) * (fader_width + 2) + 1;
            let is_selected = i == self.app.selected_track;

            // Track name (truncated)
            let name = &track.name[..track.name.len().min(fader_width as usize)];
            let name_style = if is_selected {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            buf.set_string(x, inner.y, name, name_style);

            // Fader
            let fader_height = inner.height.saturating_sub(3);
            let filled = (track.volume * fader_height as f32) as u16;

            for row in 0..fader_height {
                let y = inner.y + 1 + (fader_height - 1 - row);
                let is_filled = row < filled;
                let ch = if is_filled { "█" } else { "░" };
                let color = if row > fader_height * 3 / 4 {
                    Color::Red
                } else if row > fader_height / 2 {
                    Color::Yellow
                } else {
                    Color::Green
                };
                let style = if is_filled {
                    Style::default().fg(color)
                } else {
                    Style::default().fg(Color::DarkGray)
                };
                buf.set_string(x, y, ch, style);
            }

            // Volume value
            let vol_str = format!("{:.0}%", track.volume * 100.0);
            buf.set_string(
                x,
                inner.y + inner.height - 1,
                &vol_str,
                Style::default().fg(Color::White),
            );
        }
    }
}
