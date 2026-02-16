use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Widget};

use crate::sequencer::track::InstrumentType;
use crate::tui::app::App;

/// Instrument parameter panel — shows details about the selected track's instrument.
pub struct InstrumentPanelView<'a> {
    app: &'a App,
}

impl<'a> InstrumentPanelView<'a> {
    pub fn new(app: &'a App) -> Self {
        Self { app }
    }
}

impl<'a> Widget for InstrumentPanelView<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = Block::default()
            .title(" Instrument ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));
        let inner = block.inner(area);
        block.render(area, buf);

        let track = match self.app.current_track() {
            Some(t) => t,
            None => return,
        };

        let inst_name = match &track.instrument {
            InstrumentType::Guitar => "Guitar (Karplus-Strong)".to_string(),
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
            InstrumentType::ElectricGuitar => "Electric Guitar (KS + Distortion)".to_string(),
            InstrumentType::Violin => "Bowed Strings (Waveguide)".to_string(),
        };

        let lines = vec![
            Line::from(vec![
                Span::styled("Track: ", Style::default().fg(Color::Gray)),
                Span::styled(&track.name, Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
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
                    format!("{}", track.events.len()),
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

        let param_lines = match &track.instrument {
            InstrumentType::Guitar => vec![
                Line::from("  Damping: 0.5"),
                Line::from("  Pluck position: 0.14"),
                Line::from("  Feedback: 0.998"),
            ],
            InstrumentType::Piano => vec![
                Line::from("  Model: Commuted Waveguide (Smith 1995)"),
                Line::from("  Voices: 16 polyphony"),
                Line::from("  Strings: 1 (bass) / 2 (tenor) / 3 (treble)"),
                Line::from("  Dispersion: allpass inharmonicity"),
            ],
            InstrumentType::Drums => vec![
                Line::from("  Kick freq: 150->50 Hz"),
                Line::from("  Snare noise: HP 2kHz"),
                Line::from("  HiHat: BP 8kHz"),
            ],
            InstrumentType::WaterDrop => vec![
                Line::from("  Freq sweep: 600->1000 Hz"),
                Line::from("  Decay rate: 15"),
                Line::from("  Resonance Q: 5.0"),
            ],
            InstrumentType::Rain => vec![
                Line::from("  Intensity: 0.5"),
                Line::from("  Ambient LP: 3kHz"),
                Line::from("  Drop range: C4-C7"),
            ],
            InstrumentType::Sampler(path) => vec![
                Line::from(format!("  Source: {}", path)),
                Line::from("  Root note: C4 (60)"),
                Line::from("  Mode: One-shot"),
            ],
            InstrumentType::AudioFile(path) => vec![
                Line::from(format!("  Source: {}", path)),
                Line::from("  Mode: Direct playback"),
            ],
            InstrumentType::Wind => vec![
                Line::from("  Model: Kolmogorov turbulence"),
                Line::from("  Gust freq: 0.05-0.5 Hz"),
                Line::from("  Spectrum: LP+BP+HP shaping"),
            ],
            InstrumentType::LeafDrop => vec![
                Line::from("  Model: Thin plate membrane"),
                Line::from("  Modes: 1200-3900 Hz"),
                Line::from("  Flutter: 8-16 Hz wobble"),
            ],
            InstrumentType::Grass => vec![
                Line::from("  Range: 2-8 kHz (high rustling)"),
                Line::from("  Flutter: 20 Hz (fast)"),
            ],
            InstrumentType::Leaves => vec![
                Line::from("  Range: 500-5000 Hz (mid flutter)"),
                Line::from("  Flutter: 8 Hz (medium)"),
            ],
            InstrumentType::BigTree => vec![
                Line::from("  Range: 100-1000 Hz (deep whoosh)"),
                Line::from("  Flutter: 3 Hz (slow)"),
            ],
            InstrumentType::Banyan => vec![
                Line::from("  Range: 200-4000 Hz (full)"),
                Line::from("  Whistle: 780/1150/1620 Hz"),
                Line::from("  Aeolian tones at high wind"),
            ],
            InstrumentType::SynthLead => vec![
                Line::from("  Waveform: Square (dual osc)"),
                Line::from("  ADSR: 0.01/0.1/0.7/0.3"),
                Line::from("  Filter: LP 3kHz"),
                Line::from("  FX: Chorus + Delay"),
            ],
            InstrumentType::SynthBass => vec![
                Line::from("  Waveform: Saw (dual osc)"),
                Line::from("  ADSR: 0.005/0.1/0.8/0.1"),
                Line::from("  Filter: LP 800Hz"),
            ],
            InstrumentType::SynthPad => vec![
                Line::from("  Waveform: Saw (wide detune)"),
                Line::from("  ADSR: 0.3/0.2/0.6/1.0"),
                Line::from("  Filter: LP 2kHz"),
                Line::from("  FX: Chorus + Reverb"),
            ],
            InstrumentType::SynthChip => vec![
                Line::from("  Waveform: Square (pure)"),
                Line::from("  ADSR: 0.001/0.05/0.9/0.05"),
                Line::from("  Filter: LP 8kHz"),
            ],
            InstrumentType::ElectricGuitar => vec![
                Line::from("  Model: KS (no body) + Pickup + Cab"),
                Line::from("  Pickup: Peaking 2.5kHz +8dB"),
                Line::from("  Cabinet: LP 5kHz rolloff"),
                Line::from("  FX: Dist (6) + Delay 350ms + Reverb"),
            ],
            InstrumentType::Violin => vec![
                Line::from("  Model: Waveguide bowed string"),
                Line::from("  Body: 280/580/1000 Hz resonance"),
                Line::from("  Voices: 8 polyphony"),
                Line::from("  FX: Chorus + Reverb"),
            ],
        };

        let all_lines: Vec<Line> = lines.into_iter().chain(param_lines).collect();
        let paragraph = Paragraph::new(all_lines);
        paragraph.render(inner, buf);
    }
}
