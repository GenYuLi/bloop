use crate::sequencer::event::NoteEvent;
use crate::sequencer::note::{chord_symbol_to_notes, note_name_to_midi, Duration};
use crate::sequencer::song::{Song, TimeSignature};
use crate::sequencer::track::{InstrumentType, Track};
use crate::synth::drums;

/// Parse a complete .bloop file into a Song.
pub fn parse_bloop(input: &str) -> Result<Song, String> {
    let mut song = Song::new(120.0); // default tempo

    for (line_num, line) in input.lines().enumerate() {
        let trimmed = line.trim();

        // Skip empty lines and comments
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        // Global directives
        if trimmed.starts_with("@tempo") {
            let val = trimmed
                .strip_prefix("@tempo")
                .unwrap()
                .trim()
                .parse::<f32>()
                .map_err(|_| format!("Line {}: invalid tempo value", line_num + 1))?;
            song.tempo = val;
            continue;
        }

        if trimmed.starts_with("@time") {
            let val = trimmed.strip_prefix("@time").unwrap().trim();
            let parts: Vec<&str> = val.split('/').collect();
            if parts.len() == 2 {
                let num = parts[0]
                    .parse::<u8>()
                    .map_err(|_| format!("Line {}: invalid time signature", line_num + 1))?;
                let den = parts[1]
                    .parse::<u8>()
                    .map_err(|_| format!("Line {}: invalid time signature", line_num + 1))?;
                song.time_signature = TimeSignature {
                    numerator: num,
                    denominator: den,
                };
            }
            continue;
        }

        // Track definition: "track <name> <instrument> { ... }"
        if trimmed.starts_with("track ") {
            let track = parse_track_block(trimmed, input, line_num)?;
            song.add_track(track);
        }
    }

    Ok(song)
}

/// Parse a track block (may span multiple lines).
/// Format: track <name> <instrument> { <events> }
fn parse_track_block(first_line: &str, full_input: &str, start_line: usize) -> Result<Track, String> {
    // Parse "track <name> <instrument> {"
    let parts: Vec<&str> = first_line.splitn(4, ' ').collect();
    if parts.len() < 3 {
        return Err(format!(
            "Line {}: expected 'track <name> <instrument> {{ ... }}'",
            start_line + 1
        ));
    }

    let name = parts[1].to_string();
    let instrument_str = parts[2].trim_end_matches('{').trim();
    let instrument = InstrumentType::from_str(instrument_str).ok_or_else(|| {
        format!(
            "Line {}: unknown instrument '{}'",
            start_line + 1,
            instrument_str
        )
    })?;

    let mut track = Track::new(name, instrument.clone());

    // Collect content between { and }
    let mut content = String::new();
    let mut found_open = first_line.contains('{');
    let mut found_close = false;

    for line in full_input.lines().skip(start_line) {
        let trimmed = line.trim();
        if trimmed.contains('{') {
            found_open = true;
            // Get content after {
            if let Some(after) = trimmed.split('{').nth(1) {
                let before_close = after.split('}').next().unwrap_or(after);
                content.push_str(before_close);
                content.push(' ');
            }
            if trimmed.contains('}') {
                found_close = true;
                break;
            }
            continue;
        }
        if found_open {
            if trimmed.contains('}') {
                let before = trimmed.split('}').next().unwrap_or("");
                content.push_str(before);
                found_close = true;
                break;
            }
            // Strip comments
            let without_comment = if let Some(idx) = trimmed.find('#') {
                &trimmed[..idx]
            } else {
                trimmed
            };
            content.push_str(without_comment);
            content.push(' ');
        }
    }

    if !found_open || !found_close {
        return Err(format!(
            "Line {}: track block missing {{ }}",
            start_line + 1
        ));
    }

    // Extract @param directives from whitespace-separated tokens
    // Format: @param <key> <value> — consumes three consecutive tokens
    let mut clean_tokens: Vec<&str> = Vec::new();
    let tokens: Vec<&str> = content.split_whitespace().collect();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "@param" {
            if i + 2 >= tokens.len() {
                return Err(format!(
                    "Line {}: @param requires key and value (e.g. @param brightness 0.7)",
                    start_line + 1
                ));
            }
            let key = tokens[i + 1];
            let val_str = tokens[i + 2];
            let val: f32 = val_str.parse().map_err(|_| {
                format!(
                    "Line {}: invalid @param value '{}' for key '{}'",
                    start_line + 1, val_str, key
                )
            })?;
            track.instrument_params.insert(key.to_string(), val);
            i += 3;
        } else {
            clean_tokens.push(tokens[i]);
            i += 1;
        }
    }
    let clean_content = clean_tokens.join(" ");

    // Parse the content according to instrument type
    let events = match instrument {
        InstrumentType::Drums => parse_drum_events(&clean_content)?,
        _ => parse_melodic_events(&clean_content)?,
    };

    track.events = events;
    track.sort_events();
    Ok(track)
}

/// Parse melodic events: "C4:q D4:q E4:h | A4:q _:e G4:e"
fn parse_melodic_events(content: &str) -> Result<Vec<NoteEvent>, String> {
    let mut events = Vec::new();
    let mut current_beat: f32 = 0.0;

    // Split by whitespace and bars
    let tokens: Vec<&str> = content.split_whitespace().collect();

    for token in tokens {
        if token == "|" {
            continue; // Bar lines are visual only
        }

        // Rest: "_:duration"
        if token.starts_with('_') {
            if let Some(dur_str) = token.strip_prefix("_:") {
                if let Some(dur) = parse_duration_str(dur_str) {
                    current_beat += dur.beats();
                } else {
                    current_beat += 1.0; // default quarter note
                }
            } else {
                current_beat += 1.0;
            }
            continue;
        }

        // Check for chord symbol (e.g., "Cmaj:h", "Am:q")
        if let Some((chord_part, dur_str)) = token.rsplit_once(':') {
            if let Some(dur) = parse_duration_str(dur_str) {
                // Try as a single note first (e.g., "C4")
                if let Some(midi) = note_name_to_midi(chord_part) {
                    events.push(NoteEvent {
                        beat: current_beat,
                        duration_beats: dur.beats(),
                        note: midi,
                        velocity: 0.8,
                    });
                    current_beat += dur.beats();
                }
                // Try as chord symbol (e.g., "Cmaj", "Am")
                else if let Some(notes) = chord_symbol_to_notes(chord_part, 4) {
                    for note in notes {
                        events.push(NoteEvent {
                            beat: current_beat,
                            duration_beats: dur.beats(),
                            note,
                            velocity: 0.7,
                        });
                    }
                    current_beat += dur.beats();
                } else {
                    return Err(format!("Unknown note or chord: '{}'", chord_part));
                }
            } else {
                return Err(format!("Unknown duration in: '{}'", token));
            }
        } else {
            return Err(format!("Expected note:duration format, got: '{}'", token));
        }
    }

    Ok(events)
}

/// Parse drum events: "K _ S _ K _ S _ | H H H H"
fn parse_drum_events(content: &str) -> Result<Vec<NoteEvent>, String> {
    let mut events = Vec::new();
    let mut current_beat: f32 = 0.0;
    let beat_step = 0.5; // Each drum token = eighth note by default

    let tokens: Vec<&str> = content.split_whitespace().collect();

    for token in tokens {
        if token == "|" {
            continue;
        }

        if token == "_" {
            current_beat += beat_step;
            continue;
        }

        let (note, vel) = match token {
            "K" | "k" => (drums::KICK_NOTE, 0.9),
            "S" | "s" => (drums::SNARE_NOTE, 0.85),
            "H" | "h" => (drums::HIHAT_CLOSED_NOTE, 0.7),
            "O" | "o" => (drums::HIHAT_OPEN_NOTE, 0.7),
            "C" | "c" => (drums::CYMBAL_NOTE, 0.8),
            other => {
                return Err(format!(
                    "Unknown drum symbol: '{}' (use K/S/H/O/C/_)",
                    other
                ));
            }
        };

        events.push(NoteEvent {
            beat: current_beat,
            duration_beats: beat_step,
            note,
            velocity: vel,
        });

        current_beat += beat_step;
    }

    Ok(events)
}

fn parse_duration_str(s: &str) -> Option<Duration> {
    if s.len() == 1 {
        Duration::from_char(s.chars().next()?)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_bloop() {
        let input = r#"
@tempo 120
@time 4/4

track melody guitar {
    C4:q D4:q E4:q G4:q |
}
"#;
        let song = parse_bloop(input).unwrap();
        assert_eq!(song.tempo, 120.0);
        assert_eq!(song.tracks.len(), 1);
        assert_eq!(song.tracks[0].events.len(), 4);
    }

    #[test]
    fn test_parse_drum_pattern() {
        let input = r#"
@tempo 100

track beat drums {
    K _ S _ K _ S _ |
}
"#;
        let song = parse_bloop(input).unwrap();
        assert_eq!(song.tracks[0].events.len(), 4); // 4 hits, 4 rests
    }
}
