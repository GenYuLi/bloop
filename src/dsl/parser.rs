use std::collections::HashMap;

use crate::dsp::graph::definition::{EdgeDef, FeedbackEdgeDef, GraphDefinition, NodeDef};
use crate::dsl::token::{suggest_closest, KNOWN_CHORD_QUALITIES, KNOWN_DRUM_SYMBOLS, KNOWN_INSTRUMENTS};
use crate::sequencer::event::NoteEvent;
use crate::sequencer::note::{chord_symbol_to_notes, note_name_to_midi, Duration};
use crate::sequencer::song::{Song, TimeSignature};
use crate::sequencer::track::{InstrumentType, Track};
use crate::synth::drums;

/// Parse a complete .bloop file into a Song.
pub fn parse_bloop(input: &str) -> Result<Song, String> {
    let mut song = Song::new(120.0); // default tempo
    let lines: Vec<&str> = input.lines().collect();
    let mut line_num = 0;
    let mut instrument_registry: HashMap<String, GraphDefinition> = HashMap::new();

    while line_num < lines.len() {
        let trimmed = lines[line_num].trim();

        // Skip empty lines and comments
        if trimmed.is_empty() || trimmed.starts_with('#') {
            line_num += 1;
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
            line_num += 1;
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
            line_num += 1;
            continue;
        }

        // Instrument definition: "instrument <name> { ... }"
        if trimmed.starts_with("instrument ") {
            let (name, def, end_line) = parse_instrument_block(input, line_num)?;
            instrument_registry.insert(name, def);
            line_num = end_line + 1;
            continue;
        }

        // Track definition: "track <name> <instrument> { ... }"
        if trimmed.starts_with("track ") {
            let beats_per_bar = song.time_signature.numerator as f32;
            let (track, end_line) = parse_track_block(
                trimmed, input, line_num, beats_per_bar, &instrument_registry,
            )?;
            song.add_track(track);
            line_num = end_line + 1;
            continue;
        }

        line_num += 1;
    }

    Ok(song)
}

/// Parse a track block (may span multiple lines).
/// Format: track <name> <instrument> { <events> }
/// Returns the parsed Track and the line number of the closing `}`.
fn parse_track_block(
    first_line: &str,
    full_input: &str,
    start_line: usize,
    beats_per_bar: f32,
    instrument_registry: &HashMap<String, GraphDefinition>,
) -> Result<(Track, usize), String> {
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

    // First check the instrument registry for graph instruments
    let instrument = if let Some(def) = instrument_registry.get(instrument_str) {
        InstrumentType::Graph(def.clone())
    } else {
        InstrumentType::from_str(instrument_str).ok_or_else(|| {
            // Also check registry names for suggestions
            let mut all_known: Vec<&str> = KNOWN_INSTRUMENTS.to_vec();
            for key in instrument_registry.keys() {
                all_known.push(key.as_str());
            }
            let suggestion = suggest_closest(instrument_str, &all_known, 3)
                .map(|s| format!(" (did you mean '{}'?)", s))
                .unwrap_or_default();
            format!(
                "Line {}: unknown instrument '{}'{}",
                start_line + 1,
                instrument_str,
                suggestion,
            )
        })?
    };

    let mut track = Track::new(name, instrument.clone());
    let mut transpose: i8 = 0;
    let mut ambient_duration_beats: Option<f32> = None;

    // Collect content between { and }
    let mut content = String::new();
    let mut found_open = first_line.contains('{');
    let mut found_close = false;
    let mut end_line = start_line;

    for (offset, line) in full_input.lines().skip(start_line).enumerate() {
        let trimmed = line.trim();
        let current_line = start_line + offset;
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
                end_line = current_line;
                break;
            }
            continue;
        }
        if found_open {
            if trimmed.contains('}') {
                let before = trimmed.split('}').next().unwrap_or("");
                content.push_str(before);
                found_close = true;
                end_line = current_line;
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

    // Extract @directives from whitespace-separated tokens
    let mut clean_tokens: Vec<&str> = Vec::new();
    let tokens: Vec<&str> = content.split_whitespace().collect();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "@param" {
            // @param <key> <value> — consumes three tokens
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
        } else if tokens[i] == "@volume" {
            // @volume <value> — consumes two tokens
            if i + 1 >= tokens.len() {
                return Err(format!(
                    "Line {}: @volume requires a value (e.g. @volume 0.7)",
                    start_line + 1
                ));
            }
            let val_str = tokens[i + 1];
            track.volume = val_str.parse::<f32>().map_err(|_| {
                format!(
                    "Line {}: invalid @volume value '{}'",
                    start_line + 1, val_str
                )
            })?;
            i += 2;
        } else if tokens[i] == "@transpose" {
            // @transpose <+/-N> — semitone offset, consumes two tokens
            if i + 1 >= tokens.len() {
                return Err(format!(
                    "Line {}: @transpose requires a value (e.g. @transpose +2)",
                    start_line + 1
                ));
            }
            let val_str = tokens[i + 1];
            transpose = val_str.parse::<i8>().map_err(|_| {
                format!(
                    "Line {}: invalid @transpose value '{}' (expected integer like +2 or -3)",
                    start_line + 1, val_str
                )
            })?;
            i += 2;
        } else if tokens[i] == "@duration" {
            // @duration <Nbars> or <Nbeats> — for ambient tracks
            if i + 1 >= tokens.len() {
                return Err(format!(
                    "Line {}: @duration requires a value (e.g. @duration 8bars or @duration 32beats)",
                    start_line + 1
                ));
            }
            let val_str = tokens[i + 1];
            ambient_duration_beats = Some(parse_ambient_duration(val_str, beats_per_bar)
                .ok_or_else(|| format!(
                    "Line {}: invalid @duration value '{}' (expected Nbars or Nbeats, e.g. 8bars, 32beats)",
                    start_line + 1, val_str
                ))?);
            i += 2;
        } else {
            clean_tokens.push(tokens[i]);
            i += 1;
        }
    }
    let clean_content = clean_tokens.join(" ");

    // Expand repeat markers: [: ... :] xN
    let expanded = expand_repeats(&clean_content)
        .map_err(|e| format!("Line {}: {}", start_line + 1, e))?;

    // Parse the content according to instrument type
    let mut events = match instrument {
        InstrumentType::Drums => parse_drum_events(&expanded)?,
        _ => parse_melodic_events(&expanded)?,
    };

    // If @duration was set and no events were parsed, generate fill events
    if let Some(total_beats) = ambient_duration_beats {
        if events.is_empty() {
            let mut beat = 0.0;
            while beat < total_beats {
                let dur = (total_beats - beat).min(4.0); // whole notes
                events.push(NoteEvent {
                    beat,
                    duration_beats: dur,
                    note: 60, // C4 placeholder for ambient
                    velocity: 0.8,
                });
                beat += dur;
            }
        }
    }

    // Apply @transpose
    if transpose != 0 {
        for event in &mut events {
            let new_note = event.note as i16 + transpose as i16;
            event.note = new_note.clamp(0, 127) as u8;
        }
    }

    track.events = events;
    track.sort_events();
    Ok((track, end_line))
}

/// Parse melodic events: "C4:q D4:q E4:h | A4:q _:e G4:e"
/// Velocity syntax: C4:q@0.6, C4:q! (accent=1.0), C4:q~ (ghost=0.3)
/// Uses error recovery: bad tokens are skipped (with 1.0 beat advance) and all errors collected.
pub fn parse_melodic_events(content: &str) -> Result<Vec<NoteEvent>, String> {
    let mut events = Vec::new();
    let mut errors = Vec::new();
    let mut current_beat: f32 = 0.0;

    // Split by whitespace and bars
    let tokens: Vec<&str> = content.split_whitespace().collect();

    for (tok_idx, token) in tokens.iter().enumerate() {
        if *token == "|" {
            continue; // Bar lines are visual only
        }

        // Rest: "_:duration" (supports tied: _:h~q = 3 beats)
        if token.starts_with('_') {
            if let Some(dur_str) = token.strip_prefix("_:") {
                if let Some(dur) = parse_tied_duration(dur_str) {
                    current_beat += dur;
                } else {
                    current_beat += 1.0; // default quarter note
                }
            } else {
                current_beat += 1.0;
            }
            continue;
        }

        // Split note:duration[@velocity]
        if let Some((chord_part, dur_vel_str)) = token.rsplit_once(':') {
            // Separate duration from velocity: "q@0.6" → ("q", Some(0.6))
            let (dur_str, velocity_override) = parse_velocity_suffix(dur_vel_str);

            if let Some(dur) = parse_tied_duration(dur_str) {
                // Try as a single note first (e.g., "C4")
                if let Some(midi) = note_name_to_midi(chord_part) {
                    let velocity = velocity_override.unwrap_or(0.8);
                    events.push(NoteEvent {
                        beat: current_beat,
                        duration_beats: dur,
                        note: midi,
                        velocity,
                    });
                    current_beat += dur;
                }
                // Try as chord symbol (e.g., "Cmaj", "Am", "C3maj")
                else if let Some(notes) = {
                    let (chord_name, octave) = split_chord_octave(chord_part);
                    chord_symbol_to_notes(&chord_name, octave)
                } {
                    let velocity = velocity_override.unwrap_or(0.7);
                    for note in notes {
                        events.push(NoteEvent {
                            beat: current_beat,
                            duration_beats: dur,
                            note,
                            velocity,
                        });
                    }
                    current_beat += dur;
                } else {
                    let suggestion = extract_chord_quality(chord_part)
                        .and_then(|q| suggest_closest(q, KNOWN_CHORD_QUALITIES, 2))
                        .map(|s| format!(", did you mean '{}'?", s))
                        .unwrap_or_default();
                    errors.push(format!(
                        "Token {}: unknown note or chord '{}' (near: {}){}",
                        tok_idx + 1,
                        chord_part,
                        nearby_context(&tokens, tok_idx),
                        suggestion,
                    ));
                    current_beat += 1.0; // skip with 1 beat
                }
            } else {
                errors.push(format!(
                    "Token {}: unknown duration '{}' in '{}' (expected w/h/q/e/s or number, near: {})",
                    tok_idx + 1,
                    dur_str,
                    token,
                    nearby_context(&tokens, tok_idx),
                ));
                current_beat += 1.0;
            }
        } else {
            errors.push(format!(
                "Token {}: expected note:duration format, got '{}' (near: {})",
                tok_idx + 1,
                token,
                nearby_context(&tokens, tok_idx),
            ));
            current_beat += 1.0;
        }
    }

    if errors.is_empty() {
        Ok(events)
    } else {
        Err(errors.join("\n"))
    }
}

/// Parse drum events: "K _ S _ K _ S _ | H H H H"
/// Supports velocity: K! (accent=1.0), S~ (ghost=0.3), K@0.5
/// Supports duration: K:s, H:e (default=0.5 beats if no duration)
/// Uses error recovery: bad tokens are skipped and all errors collected.
pub fn parse_drum_events(content: &str) -> Result<Vec<NoteEvent>, String> {
    let mut events = Vec::new();
    let mut errors = Vec::new();
    let mut current_beat: f32 = 0.0;
    let default_step: f32 = 0.5; // Each drum token = eighth note by default

    let tokens: Vec<&str> = content.split_whitespace().collect();

    for (tok_idx, token) in tokens.iter().enumerate() {
        if *token == "|" {
            continue;
        }

        if *token == "_" {
            current_beat += default_step;
            continue;
        }

        // Check for rest with duration: _:s, _:q etc.
        if token.starts_with("_:") {
            if let Some(dur_str) = token.strip_prefix("_:") {
                let dur = parse_duration_str(dur_str).unwrap_or(default_step);
                current_beat += dur;
            }
            continue;
        }

        // Check for duration: K:s, H:e etc.
        let (sym_vel_part, step) = if let Some((sym, dur_str)) = token.split_once(':') {
            let dur = parse_duration_str(dur_str).unwrap_or(default_step);
            (sym, dur)
        } else {
            (*token, default_step)
        };

        // Strip velocity suffix from symbol: K!, S~, K@0.5
        let (sym, vel_override) = parse_drum_velocity(sym_vel_part);

        let (note, default_vel) = match drum_symbol(sym) {
            Some(nv) => nv,
            None => {
                let suggestion = suggest_closest(sym, KNOWN_DRUM_SYMBOLS, 1)
                    .map(|s| format!(", did you mean '{}'?", s))
                    .unwrap_or_default();
                errors.push(format!(
                    "Token {}: unknown drum symbol '{}' (use K/S/H/O/C/_, near: {}){}",
                    tok_idx + 1,
                    sym,
                    nearby_context(&tokens, tok_idx),
                    suggestion,
                ));
                current_beat += step;
                continue;
            }
        };

        events.push(NoteEvent {
            beat: current_beat,
            duration_beats: step,
            note,
            velocity: vel_override.unwrap_or(default_vel),
        });

        current_beat += step;
    }

    if errors.is_empty() {
        Ok(events)
    } else {
        Err(errors.join("\n"))
    }
}

/// Parse an ambient duration value: "8bars" → 32.0, "32beats" → 32.0
fn parse_ambient_duration(s: &str, beats_per_bar: f32) -> Option<f32> {
    if let Some(n_str) = s.strip_suffix("bars") {
        let n: f32 = n_str.parse().ok()?;
        Some(n * beats_per_bar)
    } else if let Some(n_str) = s.strip_suffix("beats") {
        n_str.parse().ok()
    } else {
        // Try as plain number (beats)
        s.parse().ok()
    }
}

/// Expand repeat markers in content: "[: K H S H :] x4" → "K H S H K H S H K H S H K H S H"
/// Supports nested repeats. Default repeat count is 2 if xN is omitted.
fn expand_repeats(content: &str) -> Result<String, String> {
    let mut result = content.to_string();

    // Process from innermost to outermost (repeat until no more markers)
    loop {
        // Find the innermost [: ... :] pair (one with no nested [: inside)
        let open = result.rfind("[:");
        if open.is_none() {
            break;
        }
        let open = open.unwrap();

        // Find matching :]
        let close = result[open + 2..].find(":]");
        if close.is_none() {
            return Err("Unmatched '[:', missing ':]'".to_string());
        }
        let close_abs = open + 2 + close.unwrap();

        // Content between [: and :]
        let inner = result[open + 2..close_abs].trim().to_string();

        // Look for xN after :]
        let after_close = &result[close_abs + 2..];
        let after_trimmed = after_close.trim_start();

        let (repeat_count, consume_len) = if after_trimmed.starts_with('x') || after_trimmed.starts_with('X') {
            // Parse the number after x
            let num_start = 1; // skip 'x'
            let num_str: String = after_trimmed[num_start..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if num_str.is_empty() {
                (2usize, 0usize)
            } else {
                let n: usize = num_str.parse().unwrap_or(2);
                // Calculate how much of `after_close` to consume
                let ws_len = after_close.len() - after_trimmed.len();
                (n, ws_len + 1 + num_str.len()) // whitespace + 'x' + digits
            }
        } else {
            (2, 0)
        };

        // Build the expanded content
        let mut expanded = String::new();
        for i in 0..repeat_count {
            if i > 0 {
                expanded.push(' ');
            }
            expanded.push_str(&inner);
        }

        // Replace in result
        let end_pos = close_abs + 2 + consume_len;
        result = format!("{}{}{}", &result[..open], expanded, &result[end_pos..]);
    }

    // Check for unmatched :]
    if result.contains(":]") {
        return Err("Unmatched ':]', missing '[:'".to_string());
    }

    Ok(result)
}

/// Parse a possibly tied duration string: "h~q" → 2.0+1.0 = 3.0
/// Falls back to parse_duration_str for non-tied durations.
fn parse_tied_duration(s: &str) -> Option<f32> {
    if s.contains('~') {
        let mut total = 0.0;
        for part in s.split('~') {
            total += parse_duration_str(part)?;
        }
        Some(total)
    } else {
        parse_duration_str(s)
    }
}

/// Parse velocity suffix from a duration string.
/// "q@0.6" → ("q", Some(0.6)), "q!" → ("q", Some(1.0)), "q~" → ("q", Some(0.3))
/// "q" → ("q", None)
fn parse_velocity_suffix(s: &str) -> (&str, Option<f32>) {
    if let Some(pos) = s.find('@') {
        let dur_part = &s[..pos];
        let vel_str = &s[pos + 1..];
        if let Ok(vel) = vel_str.parse::<f32>() {
            return (dur_part, Some(vel.clamp(0.0, 1.0)));
        }
        (s, None)
    } else if s.ends_with('!') {
        (&s[..s.len() - 1], Some(1.0))
    } else if s.ends_with('~') {
        (&s[..s.len() - 1], Some(0.3))
    } else {
        (s, None)
    }
}

/// Parse velocity modifier from a drum symbol: K!, S~, K@0.5
/// Returns (clean_symbol, velocity_override)
fn parse_drum_velocity(s: &str) -> (&str, Option<f32>) {
    if let Some(pos) = s.find('@') {
        let sym = &s[..pos];
        let vel_str = &s[pos + 1..];
        if let Ok(vel) = vel_str.parse::<f32>() {
            return (sym, Some(vel.clamp(0.0, 1.0)));
        }
        (s, None)
    } else if s.ends_with('!') {
        (&s[..s.len() - 1], Some(1.0))
    } else if s.ends_with('~') {
        (&s[..s.len() - 1], Some(0.3))
    } else {
        (s, None)
    }
}

/// Extract the chord quality part from a chord symbol (after root note + accidental).
fn extract_chord_quality(symbol: &str) -> Option<&str> {
    let bytes = symbol.as_bytes();
    if bytes.is_empty() { return None; }
    let mut i = 1; // skip root note letter
    if i < bytes.len() && (bytes[i] == b'#' || bytes[i] == b'b') {
        i += 1;
    }
    // Skip octave digit if present
    if i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    let quality = &symbol[i..];
    if quality.is_empty() { None } else { Some(quality) }
}

/// Map a drum symbol to (midi_note, default_velocity).
fn drum_symbol(s: &str) -> Option<(u8, f32)> {
    match s {
        "K" | "k" => Some((drums::KICK_NOTE, 0.9)),
        "S" | "s" => Some((drums::SNARE_NOTE, 0.85)),
        "H" | "h" => Some((drums::HIHAT_CLOSED_NOTE, 0.7)),
        "O" | "o" => Some((drums::HIHAT_OPEN_NOTE, 0.7)),
        "C" | "c" => Some((drums::CYMBAL_NOTE, 0.8)),
        _ => None,
    }
}

/// Split a chord symbol into (quality_symbol, octave).
/// E.g., "C3maj" → ("Cmaj", 3), "Am7" → ("Am7", 4), "F#5dim" → ("F#dim", 5)
fn split_chord_octave(symbol: &str) -> (String, u8) {
    let bytes = symbol.as_bytes();
    if bytes.is_empty() {
        return (symbol.to_string(), 4);
    }

    // Skip root note letter
    let mut i = 1;
    // Skip accidental (# or b)
    if i < bytes.len() && (bytes[i] == b'#' || bytes[i] == b'b') {
        i += 1;
    }

    // Check if the next character is a digit (octave number)
    if i < bytes.len() && bytes[i].is_ascii_digit() {
        let octave = (bytes[i] - b'0') as u8;
        // Reconstruct: root + accidental + quality (skipping the digit)
        let before = &symbol[..i];
        let after = &symbol[i + 1..];
        (format!("{}{}", before, after), octave)
    } else {
        (symbol.to_string(), 4)
    }
}

/// Parse a duration string into beats. Supports:
/// - Single char: w(4.0), h(2.0), q(1.0), e(0.5), s(0.25)
/// - Dotted: q.(1.5), h.(3.0) — multiply by 1.5
/// - Triplet: qt(0.667), et(0.333) — multiply by 2/3
/// - Numeric: 1.5, 0.333, 3 — direct beat count
fn parse_duration_str(s: &str) -> Option<f32> {
    // Try numeric first (e.g. "1.5", "0.333", "16")
    if let Ok(beats) = s.parse::<f32>() {
        if beats > 0.0 {
            return Some(beats);
        }
    }

    // Single char duration letter
    if s.len() == 1 {
        return Duration::from_char(s.chars().next()?).map(|d| d.beats());
    }

    // Two-char: dotted (q.) or triplet (qt)
    if s.len() == 2 {
        let base_char = s.chars().next()?;
        let suffix = s.chars().nth(1)?;
        let base = Duration::from_char(base_char)?.beats();
        return match suffix {
            '.' => Some(base * 1.5),
            't' => Some(base * 2.0 / 3.0),
            _ => None,
        };
    }

    None
}

/// Return a short context string showing tokens around a given index.
fn nearby_context(tokens: &[&str], idx: usize) -> String {
    let start = idx.saturating_sub(1);
    let end = (idx + 2).min(tokens.len());
    tokens[start..end].join(" ")
}

/// Parse an `instrument <name> { ... }` block into a GraphDefinition.
///
/// Syntax inside the block:
///   node <id> = <type>(key=val, ...)
///   connect <a> -> <b> -> <c>          (chain expands to multiple edges)
///   feedback <source> -> <target> (decay=N)
///   output <node>
fn parse_instrument_block(
    full_input: &str,
    start_line: usize,
) -> Result<(String, GraphDefinition, usize), String> {
    let lines: Vec<&str> = full_input.lines().collect();
    let first = lines[start_line].trim();

    // Parse "instrument <name> {"
    let after_kw = first
        .strip_prefix("instrument ")
        .ok_or_else(|| format!("Line {}: expected 'instrument <name> {{ ... }}'", start_line + 1))?
        .trim();

    let name = after_kw
        .split_whitespace()
        .next()
        .ok_or_else(|| format!("Line {}: missing instrument name", start_line + 1))?
        .trim_end_matches('{')
        .to_string();

    // Collect content between { and }
    let mut content_lines: Vec<String> = Vec::new();
    let mut found_open = first.contains('{');
    let mut found_close = false;
    let mut end_line = start_line;

    for offset in 0..lines.len().saturating_sub(start_line) {
        let line = lines[start_line + offset].trim();
        let current_line = start_line + offset;

        if !found_open {
            if line.contains('{') {
                found_open = true;
            }
            continue;
        }

        if line.contains('}') {
            // Get content before }
            let before = line.split('}').next().unwrap_or("");
            // If this is also the opening line, extract after {
            if current_line == start_line && line.contains('{') {
                if let Some(after) = line.split('{').nth(1) {
                    let inner = after.split('}').next().unwrap_or(after);
                    content_lines.push(inner.to_string());
                }
            } else {
                content_lines.push(before.to_string());
            }
            found_close = true;
            end_line = current_line;
            break;
        }

        if current_line == start_line {
            // Get content after { on the first line
            if let Some(after) = line.split('{').nth(1) {
                content_lines.push(after.to_string());
            }
        } else {
            // Strip comments
            let without_comment = if let Some(idx) = line.find('#') {
                &line[..idx]
            } else {
                line
            };
            content_lines.push(without_comment.to_string());
        }
    }

    if !found_open || !found_close {
        return Err(format!(
            "Line {}: instrument block missing {{ }}",
            start_line + 1
        ));
    }

    // Parse the content lines
    let mut node_defs: Vec<NodeDef> = Vec::new();
    let mut edges: Vec<EdgeDef> = Vec::new();
    let mut feedback_edges: Vec<FeedbackEdgeDef> = Vec::new();
    let mut output_node: Option<String> = None;

    for (rel_line, content) in content_lines.iter().enumerate() {
        let trimmed = content.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let abs_line = start_line + rel_line + 1;

        if trimmed.starts_with("node ") {
            let node_def = parse_node_line(trimmed, abs_line)?;
            node_defs.push(node_def);
        } else if trimmed.starts_with("connect ") {
            let new_edges = parse_connect_line(trimmed, abs_line)?;
            edges.extend(new_edges);
        } else if trimmed.starts_with("feedback ") {
            let fb = parse_feedback_line(trimmed, abs_line)?;
            feedback_edges.push(fb);
        } else if trimmed.starts_with("output ") {
            let out = trimmed
                .strip_prefix("output ")
                .unwrap()
                .trim()
                .to_string();
            output_node = Some(out);
        } else {
            return Err(format!(
                "Line {}: unrecognized instrument block statement: '{}'",
                abs_line + 1, trimmed
            ));
        }
    }

    let output_node = output_node.ok_or_else(|| {
        format!(
            "Line {}: instrument '{}' missing 'output <node>' statement",
            start_line + 1, name
        )
    })?;

    let def = GraphDefinition {
        name: name.clone(),
        node_defs,
        edges,
        feedback_edges,
        output_node,
    };

    Ok((name, def, end_line))
}

/// Parse: `node <id> = <type>(key=val, key=val, ...)`
/// Also supports: `node <id> = <type>` (no params)
fn parse_node_line(line: &str, abs_line: usize) -> Result<NodeDef, String> {
    let rest = line.strip_prefix("node ").unwrap().trim();

    // Split on '='
    let (id_part, type_part) = rest.split_once('=').ok_or_else(|| {
        format!("Line {}: node definition missing '=' (expected: node <id> = <type>(...))", abs_line + 1)
    })?;

    let id = id_part.trim().to_string();
    let type_part = type_part.trim();

    // Parse type and optional params: "sine(frequency=440)" or just "sine"
    let (node_type, params) = if let Some(paren_start) = type_part.find('(') {
        let type_name = type_part[..paren_start].trim().to_string();
        let params_str = type_part[paren_start + 1..]
            .trim_end_matches(')')
            .trim();
        let params = parse_param_list(params_str, abs_line)?;
        (type_name, params)
    } else {
        (type_part.to_string(), HashMap::new())
    };

    Ok(NodeDef {
        id,
        node_type,
        params,
    })
}

/// Parse a comma-separated list of key=value pairs.
fn parse_param_list(s: &str, abs_line: usize) -> Result<HashMap<String, f32>, String> {
    let mut params = HashMap::new();
    if s.is_empty() {
        return Ok(params);
    }
    for pair in s.split(',') {
        let pair = pair.trim();
        if pair.is_empty() {
            continue;
        }
        let (key, val_str) = pair.split_once('=').ok_or_else(|| {
            format!("Line {}: invalid parameter '{}' (expected key=value)", abs_line + 1, pair)
        })?;
        let val: f32 = val_str.trim().parse().map_err(|_| {
            format!("Line {}: invalid parameter value '{}' for '{}'", abs_line + 1, val_str.trim(), key.trim())
        })?;
        params.insert(key.trim().to_string(), val);
    }
    Ok(params)
}

/// Parse: `connect <a> -> <b> -> <c>` (chain expansion)
/// Also supports port specifiers: `<node>.<port>` where port is a number.
fn parse_connect_line(line: &str, abs_line: usize) -> Result<Vec<EdgeDef>, String> {
    let rest = line.strip_prefix("connect ").unwrap().trim();
    let parts: Vec<&str> = rest.split("->").map(|s| s.trim()).collect();

    if parts.len() < 2 {
        return Err(format!(
            "Line {}: connect requires at least two nodes (e.g. connect a -> b)",
            abs_line + 1
        ));
    }

    let mut edges = Vec::new();
    for i in 0..parts.len() - 1 {
        let (from_node, from_port) = parse_node_port(parts[i]);
        let (to_node, to_port) = parse_node_port(parts[i + 1]);
        edges.push(EdgeDef {
            from_node,
            from_port,
            to_node,
            to_port,
        });
    }

    Ok(edges)
}

/// Parse `node.port` or just `node` (default port 0).
fn parse_node_port(s: &str) -> (String, usize) {
    if let Some((node, port_str)) = s.rsplit_once('.') {
        if let Ok(port) = port_str.parse::<usize>() {
            return (node.to_string(), port);
        }
    }
    (s.to_string(), 0)
}

/// Parse: `feedback <source> -> <target> (decay=N)`
fn parse_feedback_line(line: &str, abs_line: usize) -> Result<FeedbackEdgeDef, String> {
    let rest = line.strip_prefix("feedback ").unwrap().trim();

    // Split off optional (params) at end
    let (connection_part, _params_str) = if let Some(paren_start) = rest.find('(') {
        let conn = rest[..paren_start].trim();
        let params = rest[paren_start + 1..].trim_end_matches(')').trim();
        (conn, params)
    } else {
        (rest, "")
    };

    let parts: Vec<&str> = connection_part.split("->").map(|s| s.trim()).collect();
    if parts.len() != 2 {
        return Err(format!(
            "Line {}: feedback requires exactly two nodes (e.g. feedback a -> b)",
            abs_line + 1
        ));
    }

    let (from_node, from_port) = parse_node_port(parts[0]);
    let (to_node, to_port) = parse_node_port(parts[1]);

    Ok(FeedbackEdgeDef {
        from_node,
        from_port,
        to_node,
        to_port,
    })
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

    #[test]
    fn test_split_chord_octave() {
        assert_eq!(split_chord_octave("Cmaj"), ("Cmaj".into(), 4));
        assert_eq!(split_chord_octave("C3maj"), ("Cmaj".into(), 3));
        assert_eq!(split_chord_octave("Am7"), ("Am7".into(), 4));
        assert_eq!(split_chord_octave("F#5dim"), ("F#dim".into(), 5));
        assert_eq!(split_chord_octave("Ab3"), ("Ab".into(), 3));
        assert_eq!(split_chord_octave("Bb2m7"), ("Bbm7".into(), 2));
    }

    #[test]
    fn test_multi_track_no_double_parse() {
        let input = r#"
@tempo 140

track melody guitar {
    C4:q D4:q E4:q G4:q |
}

track bass bass {
    C2:h E2:h |
}

track beat drums {
    K _ S _ |
}
"#;
        let song = parse_bloop(input).unwrap();
        assert_eq!(song.tracks.len(), 3);
        assert_eq!(song.tracks[0].events.len(), 4);
        assert_eq!(song.tracks[1].events.len(), 2);
        assert_eq!(song.tracks[2].events.len(), 2);
    }

    #[test]
    fn test_chord_octave_in_bloop() {
        let input = r#"
track pad pad {
    C3maj:h Ab5maj:w
}
"#;
        let song = parse_bloop(input).unwrap();
        let events = &song.tracks[0].events;
        // C3maj should produce MIDI 48, 52, 55 (C3=48, E3=52, G3=55)
        assert_eq!(events[0].note, 48);
        assert_eq!(events[1].note, 52);
        assert_eq!(events[2].note, 55);
        // Ab5maj should be at octave 5: Ab5=80, C6=84, Eb6=87
        assert_eq!(events[3].note, 80);
        assert_eq!(events[4].note, 84);
        assert_eq!(events[5].note, 87);
    }

    #[test]
    fn test_duration_parsing() {
        // Basic durations
        assert_eq!(parse_duration_str("w"), Some(4.0));
        assert_eq!(parse_duration_str("h"), Some(2.0));
        assert_eq!(parse_duration_str("q"), Some(1.0));
        assert_eq!(parse_duration_str("e"), Some(0.5));
        assert_eq!(parse_duration_str("s"), Some(0.25));

        // Dotted durations
        assert_eq!(parse_duration_str("q."), Some(1.5));
        assert_eq!(parse_duration_str("h."), Some(3.0));
        assert_eq!(parse_duration_str("e."), Some(0.75));

        // Triplet durations
        let qt = parse_duration_str("qt").unwrap();
        assert!((qt - 2.0 / 3.0).abs() < 0.001);
        let et = parse_duration_str("et").unwrap();
        assert!((et - 1.0 / 3.0).abs() < 0.001);

        // Numeric durations
        assert_eq!(parse_duration_str("1.5"), Some(1.5));
        assert_eq!(parse_duration_str("3"), Some(3.0));
        assert_eq!(parse_duration_str("16"), Some(16.0));
        assert_eq!(parse_duration_str("0.25"), Some(0.25));

        // Invalid
        assert_eq!(parse_duration_str("x"), None);
        assert_eq!(parse_duration_str("qx"), None);
    }

    #[test]
    fn test_dotted_notes_in_bloop() {
        let input = r#"
track melody guitar {
    C4:q. D4:e G4:h.
}
"#;
        let song = parse_bloop(input).unwrap();
        let events = &song.tracks[0].events;
        assert_eq!(events.len(), 3);
        assert!((events[0].duration_beats - 1.5).abs() < 0.001); // q. = 1.5
        assert!((events[1].duration_beats - 0.5).abs() < 0.001); // e = 0.5
        assert!((events[2].duration_beats - 3.0).abs() < 0.001); // h. = 3.0
    }

    #[test]
    fn test_numeric_duration_in_bloop() {
        let input = r#"
track melody guitar {
    C4:1.5 D4:0.5 E4:3
}
"#;
        let song = parse_bloop(input).unwrap();
        let events = &song.tracks[0].events;
        assert_eq!(events.len(), 3);
        assert!((events[0].duration_beats - 1.5).abs() < 0.001);
        assert!((events[1].duration_beats - 0.5).abs() < 0.001);
        assert!((events[2].duration_beats - 3.0).abs() < 0.001);
    }

    #[test]
    fn test_multi_bar_rest() {
        let input = r#"
track melody guitar {
    _:16 C4:q
}
"#;
        let song = parse_bloop(input).unwrap();
        let events = &song.tracks[0].events;
        assert_eq!(events.len(), 1);
        assert!((events[0].beat - 16.0).abs() < 0.001); // after 16 beats rest
    }

    #[test]
    fn test_transpose_directive() {
        let input = r#"
track melody guitar {
    @transpose +2
    C4:q D4:q
}
"#;
        let song = parse_bloop(input).unwrap();
        let events = &song.tracks[0].events;
        assert_eq!(events[0].note, 62); // C4(60) + 2 = 62
        assert_eq!(events[1].note, 64); // D4(62) + 2 = 64
    }

    #[test]
    fn test_transpose_negative() {
        let input = r#"
track melody guitar {
    @transpose -12
    C4:q
}
"#;
        let song = parse_bloop(input).unwrap();
        assert_eq!(song.tracks[0].events[0].note, 48); // C4(60) - 12 = C3(48)
    }

    #[test]
    fn test_ambient_duration_bars() {
        let input = r#"
@time 4/4
track wind_bg wind {
    @duration 4bars
}
"#;
        let song = parse_bloop(input).unwrap();
        let events = &song.tracks[0].events;
        // 4 bars * 4 beats = 16 beats → 4 whole notes
        assert_eq!(events.len(), 4);
        let total: f32 = events.iter().map(|e| e.duration_beats).sum();
        assert!((total - 16.0).abs() < 0.001);
    }

    #[test]
    fn test_ambient_duration_beats() {
        let input = r#"
track rain_bg rain {
    @duration 10beats
}
"#;
        let song = parse_bloop(input).unwrap();
        let events = &song.tracks[0].events;
        // 10 beats: 4+4+2 = 3 events
        assert_eq!(events.len(), 3);
        let total: f32 = events.iter().map(|e| e.duration_beats).sum();
        assert!((total - 10.0).abs() < 0.001);
    }

    #[test]
    fn test_expand_repeats() {
        assert_eq!(expand_repeats("K H S H").unwrap(), "K H S H");
        assert_eq!(expand_repeats("[: K H :] x3").unwrap(), "K H K H K H");
        assert_eq!(expand_repeats("[: K S :] x2 H H").unwrap(), "K S K S H H");
        // Default repeat count is 2
        assert_eq!(expand_repeats("[: A B :]").unwrap(), "A B A B");
    }

    #[test]
    fn test_repeat_in_bloop() {
        let input = r#"
track beat drums {
    [: K _ S _ :] x4
}
"#;
        let song = parse_bloop(input).unwrap();
        let events = &song.tracks[0].events;
        // K _ S _ repeated 4 times = 8 hits (4 K + 4 S)
        assert_eq!(events.len(), 8);
    }

    #[test]
    fn test_repeat_melodic() {
        let input = r#"
track melody guitar {
    [: C4:q D4:q :] x2
}
"#;
        let song = parse_bloop(input).unwrap();
        let events = &song.tracks[0].events;
        assert_eq!(events.len(), 4); // C D C D
        assert_eq!(events[0].note, 60); // C4
        assert_eq!(events[1].note, 62); // D4
        assert_eq!(events[2].note, 60); // C4
        assert_eq!(events[3].note, 62); // D4
    }

    #[test]
    fn test_tie_syntax() {
        // h~q = 2+1 = 3 beats, single note_on
        let events = parse_melodic_events("C4:h~q D4:q").unwrap();
        assert_eq!(events.len(), 2);
        assert!((events[0].duration_beats - 3.0).abs() < 0.001);
        assert!((events[0].beat - 0.0).abs() < 0.001);
        assert!((events[1].beat - 3.0).abs() < 0.001); // starts after tie

        // h~h~h = 6 beats
        let events = parse_melodic_events("C4:h~h~h").unwrap();
        assert_eq!(events.len(), 1);
        assert!((events[0].duration_beats - 6.0).abs() < 0.001);

        // Tie with velocity
        let events = parse_melodic_events("C4:h~q@0.6").unwrap();
        assert!((events[0].duration_beats - 3.0).abs() < 0.001);
        assert!((events[0].velocity - 0.6).abs() < 0.001);

        // Rest with tie: _:h~q = 3 beats rest
        let events = parse_melodic_events("C4:q _:h~q D4:q").unwrap();
        assert_eq!(events.len(), 2);
        assert!((events[0].beat - 0.0).abs() < 0.001);
        assert!((events[1].beat - 4.0).abs() < 0.001); // 1.0 + 3.0
    }

    #[test]
    fn test_volume_directive() {
        let input = r#"
track melody guitar {
    @volume 0.6
    C4:q D4:q
}
"#;
        let song = parse_bloop(input).unwrap();
        assert!((song.tracks[0].volume - 0.6).abs() < 0.001);
    }

    #[test]
    fn test_velocity_melodic() {
        let events = parse_melodic_events("C4:q@0.6 D4:q! E4:q~ G4:q").unwrap();
        assert!((events[0].velocity - 0.6).abs() < 0.001); // @0.6
        assert!((events[1].velocity - 1.0).abs() < 0.001); // ! = accent
        assert!((events[2].velocity - 0.3).abs() < 0.001); // ~ = ghost
        assert!((events[3].velocity - 0.8).abs() < 0.001); // default
    }

    #[test]
    fn test_velocity_drums() {
        let events = parse_drum_events("K! S~ H@0.5 K").unwrap();
        assert!((events[0].velocity - 1.0).abs() < 0.001); // ! = accent
        assert!((events[1].velocity - 0.3).abs() < 0.001); // ~ = ghost
        assert!((events[2].velocity - 0.5).abs() < 0.001); // @0.5
        assert!((events[3].velocity - 0.9).abs() < 0.001); // default kick vel
    }

    #[test]
    fn test_drum_durations() {
        let events = parse_drum_events("K:s H:s H:s S:e K:q").unwrap();
        assert!((events[0].duration_beats - 0.25).abs() < 0.001); // s = 0.25
        assert!((events[1].duration_beats - 0.25).abs() < 0.001);
        assert!((events[2].duration_beats - 0.25).abs() < 0.001);
        assert!((events[3].duration_beats - 0.5).abs() < 0.001);  // e = 0.5
        assert!((events[4].duration_beats - 1.0).abs() < 0.001);  // q = 1.0
        // Check beat positions
        assert!((events[0].beat - 0.0).abs() < 0.001);
        assert!((events[1].beat - 0.25).abs() < 0.001);
        assert!((events[2].beat - 0.5).abs() < 0.001);
        assert!((events[3].beat - 0.75).abs() < 0.001);
        assert!((events[4].beat - 1.25).abs() < 0.001);
    }

    #[test]
    fn test_error_messages_have_context() {
        // Melodic: unknown note
        let err = parse_melodic_events("C4:q Xmaj:h G4:q").unwrap_err();
        assert!(err.contains("Token 2"), "should have token index: {}", err);
        assert!(err.contains("Xmaj"), "should contain bad token: {}", err);
        assert!(err.contains("near:"), "should have nearby context: {}", err);

        // Melodic: unknown duration
        let err = parse_melodic_events("C4:q D4:z").unwrap_err();
        assert!(err.contains("Token 2"), "should have token index: {}", err);
        assert!(err.contains("duration"), "should mention duration: {}", err);

        // Drum: unknown symbol
        let err = parse_drum_events("K _ X _ S").unwrap_err();
        assert!(err.contains("Token 3"), "should have token index: {}", err);
        assert!(err.contains("'X'"), "should contain bad symbol: {}", err);
    }

    #[test]
    fn test_did_you_mean_instrument() {
        let input = "track melody gitar { C4:q }";
        let err = parse_bloop(input).unwrap_err();
        assert!(err.contains("did you mean 'guitar'"), "should suggest guitar: {}", err);
    }

    #[test]
    fn test_error_recovery_multiple() {
        // Multiple errors in one track — all should be reported
        let err = parse_melodic_events("C4:q BAD:h C4:q ALSOBAD:w").unwrap_err();
        assert!(err.contains("BAD"), "should report first error: {}", err);
        assert!(err.contains("ALSOBAD"), "should report second error: {}", err);
        // Should contain two separate error lines
        assert!(err.lines().count() >= 2, "should have multiple error lines: {}", err);
    }

    #[test]
    fn test_drum_error_recovery() {
        let err = parse_drum_events("K X S Y K").unwrap_err();
        assert!(err.contains("'X'"), "should report X error: {}", err);
        assert!(err.contains("'Y'"), "should report Y error: {}", err);
    }

    #[test]
    fn test_did_you_mean_chord() {
        let err = parse_melodic_events("Cmjr:h").unwrap_err();
        assert!(err.contains("did you mean 'maj'"), "should suggest maj: {}", err);
    }

    #[test]
    fn test_example_demo_bloop() {
        let input = include_str!("../../examples/demo.bloop");
        let song = parse_bloop(input).unwrap();
        assert_eq!(song.tempo, 120.0);
        assert_eq!(song.tracks.len(), 3);
    }

    #[test]
    fn test_example_nature_bloop() {
        let input = include_str!("../../examples/nature.bloop");
        let song = parse_bloop(input).unwrap();
        assert_eq!(song.tempo, 60.0);
        assert_eq!(song.tracks.len(), 4);
    }

    #[test]
    fn test_example_hopes_and_dreams_bloop() {
        let input = include_str!("../../examples/hopes_and_dreams.bloop");
        let song = parse_bloop(input).unwrap();
        assert_eq!(song.tempo, 170.0);
        assert_eq!(song.tracks.len(), 6);
    }

    #[test]
    fn test_parse_instrument_block() {
        let input = r#"
instrument rich_pluck {
    node osc = sine
    node env = adsr(attack=0.001, decay=0.3, sustain=0.0, release=0.1)
    node amp = multiply
    node out = gain(level=0.8)

    connect osc -> amp.0
    connect env -> amp.1
    connect amp -> out

    output out
}

track melody rich_pluck {
    C4:q D4:q E4:q G4:q
}
"#;
        let song = parse_bloop(input).unwrap();
        assert_eq!(song.tracks.len(), 1);
        match &song.tracks[0].instrument {
            InstrumentType::Graph(def) => {
                assert_eq!(def.name, "rich_pluck");
                assert_eq!(def.node_defs.len(), 4);
                assert_eq!(def.edges.len(), 3);
                assert_eq!(def.output_node, "out");
            }
            other => panic!("Expected Graph instrument, got {:?}", other),
        }
    }

    #[test]
    fn test_instrument_block_with_feedback() {
        let input = r#"
instrument feedback_synth {
    node osc = sine
    node delay = delay_line(delay_samples=100)
    node fb = feedback_delay(decay=0.95)
    node mix = mixer(num_inputs=2)
    node out = gain(level=0.5)

    connect osc -> mix
    connect delay -> mix
    connect mix -> out
    feedback out -> delay

    output out
}
"#;
        let (name, def, _) = parse_instrument_block(input, 1).unwrap();
        assert_eq!(name, "feedback_synth");
        assert_eq!(def.feedback_edges.len(), 1);
        assert_eq!(def.feedback_edges[0].from_node, "out");
        assert_eq!(def.feedback_edges[0].to_node, "delay");
    }

    #[test]
    fn test_instrument_block_missing_output() {
        let input = r#"
instrument bad {
    node osc = sine
}
"#;
        let result = parse_instrument_block(input, 1);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("missing 'output"));
    }

    #[test]
    fn test_existing_bloop_files_unaffected() {
        // Ensure existing files still parse correctly
        let demo = include_str!("../../examples/demo.bloop");
        assert!(parse_bloop(demo).is_ok());

        let nature = include_str!("../../examples/nature.bloop");
        assert!(parse_bloop(nature).is_ok());

        let hopes = include_str!("../../examples/hopes_and_dreams.bloop");
        assert!(parse_bloop(hopes).is_ok());
    }
}
