use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Borders, Widget};

use crate::tui::app::App;

/// Timeline view — horizontal track overview.
///
/// Shows all tracks stacked vertically with their events as colored blocks.
pub struct TimelineView<'a> {
    app: &'a App,
}

impl<'a> TimelineView<'a> {
    pub fn new(app: &'a App) -> Self {
        Self { app }
    }
}

impl<'a> Widget for TimelineView<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = Block::default()
            .title(" Timeline ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));
        let inner = block.inner(area);
        block.render(area, buf);

        if inner.height < 2 || inner.width < 20 {
            return;
        }

        let track_colors = [Color::Green, Color::Blue, Color::Magenta, Color::Yellow, Color::Red];
        let beats_per_col = 0.5; // each column = half a beat
        let total_cols = inner.width.saturating_sub(12); // leave room for track name

        let rows_per_track = if self.app.song.tracks.is_empty() {
            1
        } else {
            (inner.height / self.app.song.tracks.len() as u16).max(1).min(3)
        };

        for (i, track) in self.app.song.tracks.iter().enumerate() {
            let y = inner.y + (i as u16 * rows_per_track);
            if y >= inner.y + inner.height {
                break;
            }

            let is_selected = i == self.app.selected_track;

            // Track name
            let name_style = if is_selected {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            let name = format!("{:<10}", &track.name[..track.name.len().min(10)]);
            buf.set_string(inner.x, y, &name, name_style);

            // Selection indicator
            if is_selected {
                buf.set_string(inner.x.saturating_sub(0), y, ">", name_style);
            }

            // Draw note events as blocks
            let color = track_colors[i % track_colors.len()];
            for event in track.events.iter().filter_map(|e| e.as_note()) {
                let col_start = (event.beat / beats_per_col) as u16;
                let col_end = col_start + (event.duration_beats / beats_per_col).max(1.0) as u16;

                for col in col_start..col_end {
                    if col < total_cols {
                        let x = inner.x + 12 + col;
                        if x < inner.x + inner.width {
                            buf.set_string(x, y, "▪", Style::default().fg(color));
                        }
                    }
                }
            }

            // Draw playhead
            let playhead_col = (self.app.cursor_beat / beats_per_col) as u16;
            if playhead_col < total_cols {
                let x = inner.x + 12 + playhead_col;
                if x < inner.x + inner.width {
                    buf.set_string(
                        x,
                        y,
                        "│",
                        Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                    );
                }
            }
        }
    }
}
