use std::collections::HashMap;
use serde::Deserialize;

use crate::sequencer::song::{Song, TimeSignature};
use crate::sequencer::track::{InstrumentType, Track};

/// TOML configuration for a song.
///
/// Example:
/// ```toml
/// tempo = 120
/// time_signature = "4/4"
///
/// [[tracks]]
/// name = "melody"
/// instrument = "guitar"
/// notes = "C4:q D4:q E4:q G4:q"
/// volume = 0.8
/// ```
#[derive(Debug, Deserialize)]
pub struct SongConfig {
    pub tempo: Option<f32>,
    pub time_signature: Option<String>,
    pub tracks: Vec<TrackConfig>,
}

#[derive(Debug, Deserialize)]
pub struct TrackConfig {
    pub name: String,
    pub instrument: String,
    pub notes: Option<String>,
    pub pattern: Option<String>, // for drums
    pub volume: Option<f32>,
    /// Instrument parameter overrides: [tracks.params]
    pub params: Option<HashMap<String, f32>>,
}

/// Load a Song from a TOML string.
pub fn load_song_from_toml(toml_str: &str) -> Result<Song, String> {
    let config: SongConfig =
        toml::from_str(toml_str).map_err(|e| format!("TOML parse error: {}", e))?;

    let tempo = config.tempo.unwrap_or(120.0);
    let mut song = Song::new(tempo);

    if let Some(ts) = &config.time_signature {
        let parts: Vec<&str> = ts.split('/').collect();
        if parts.len() == 2 {
            song.time_signature = TimeSignature {
                numerator: parts[0].parse().map_err(|_| "Invalid time signature")?,
                denominator: parts[1].parse().map_err(|_| "Invalid time signature")?,
            };
        }
    }

    for tc in &config.tracks {
        let instrument = InstrumentType::from_str(&tc.instrument)
            .ok_or_else(|| format!("Unknown instrument: '{}'", tc.instrument))?;

        let mut track = Track::new(tc.name.clone(), instrument.clone());
        track.volume = tc.volume.unwrap_or(0.8);

        // Apply instrument parameter overrides
        if let Some(ref params) = tc.params {
            track.instrument_params = params.clone();
        }

        // Parse events directly from notes or pattern string
        let content = match instrument {
            InstrumentType::Drums => tc.pattern.as_deref().unwrap_or(""),
            _ => tc.notes.as_deref().unwrap_or(""),
        };

        track.events = if content.is_empty() {
            Vec::new()
        } else {
            match instrument {
                InstrumentType::Drums => crate::dsl::parser::parse_drum_events(content)
                    .map_err(|e| format!("Error in track '{}': {}", tc.name, e))?,
                _ => crate::dsl::parser::parse_melodic_events(content)
                    .map_err(|e| format!("Error in track '{}': {}", tc.name, e))?,
            }
        };

        song.add_track(track);
    }

    Ok(song)
}

/// Load a Song from a TOML file path.
pub fn load_song_from_toml_file(path: &str) -> Result<Song, String> {
    let content =
        std::fs::read_to_string(path).map_err(|e| format!("Failed to read '{}': {}", path, e))?;
    load_song_from_toml(&content)
}
