use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Borders, Widget};

use crate::tui::app::App;

/// Piano roll view — grid-based note editor.
///
/// Y axis: MIDI notes (pitch)
/// X axis: time in beats
pub struct PianoRollView<'a> {
    app: &'a App,
}

impl<'a> PianoRollView<'a> {
    pub fn new(app: &'a App) -> Self {
        Self { app }
    }

    fn note_name(midi: u8) -> &'static str {
        const NAMES: [&str; 12] = [
            "C ", "C#", "D ", "D#", "E ", "F ", "F#", "G ", "G#", "A ", "A#", "B ",
        ];
        NAMES[(midi % 12) as usize]
    }
}

impl<'a> Widget for PianoRollView<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = Block::default()
            .title(" Piano Roll ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));
        let inner = block.inner(area);
        block.render(area, buf);

        if inner.height < 3 || inner.width < 10 {
            return;
        }

        let track = match self.app.current_track() {
            Some(t) => t,
            None => return,
        };

        // Show notes range around cursor
        let note_range = inner.height.saturating_sub(1) as u8;
        let top_note = (self.app.cursor_note + note_range / 2).min(127);
        let bottom_note = top_note.saturating_sub(note_range);

        let beat_start = self.app.cursor_beat;

        // Draw note labels on the left
        for row in 0..note_range.min(inner.height as u8) {
            let midi = top_note.saturating_sub(row);
            let y = inner.y + row as u16;
            let name = Self::note_name(midi);
            let octave = midi / 12;
            let label = format!("{}{}", name, octave.saturating_sub(1));

            let style = if midi == self.app.cursor_note {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else if midi % 12 == 0 {
                Style::default().fg(Color::White) // Highlight C notes
            } else {
                Style::default().fg(Color::DarkGray)
            };

            buf.set_string(inner.x, y, &label, style);

            // Draw grid line
            for col in 4..inner.width {
                let beat = beat_start + (col - 4) as f32 / 2.0;
                let is_bar = (beat % 4.0).abs() < 0.01;
                let is_beat = (beat % 1.0).abs() < 0.01;

                let ch = if is_bar { '|' } else if is_beat { '·' } else { ' ' };
                let grid_style = if is_bar {
                    Style::default().fg(Color::DarkGray)
                } else {
                    Style::default().fg(Color::Rgb(40, 40, 40))
                };
                buf.set_string(inner.x + col, y, &ch.to_string(), grid_style);
            }
        }

        // Draw notes — enumerate only Note events; selected_note_idx counts Notes only
        let mut note_counter = 0usize;
        for event in &track.events {
            let note_event = match event.as_note() {
                Some(n) => n,
                None => continue,
            };

            let idx = note_counter;
            note_counter += 1;

            if note_event.note > top_note || note_event.note < bottom_note {
                continue;
            }
            let row = (top_note - note_event.note) as u16;
            let y = inner.y + row;
            if y >= inner.y + inner.height {
                continue;
            }

            let col_start = ((note_event.beat - beat_start) * 2.0) as i32 + 4;
            let col_end = col_start + (note_event.duration_beats * 2.0).max(1.0) as i32;

            let is_selected = self.app.selected_note_idx == Some(idx);
            let style = if is_selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Black).bg(Color::Green)
            };

            for col in col_start..col_end {
                if col >= 4 && col < inner.width as i32 {
                    buf.set_string(inner.x + col as u16, y, "█", style);
                }
            }
        }
    }
}
