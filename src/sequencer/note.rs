use crate::synth::instrument::midi_to_freq;

/// A musical note with pitch and duration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Note {
    pub midi_note: u8,
    pub duration: Duration,
    pub velocity: f32,
}

/// Note duration as a fraction of a whole note.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Duration {
    Whole,      // w - 4 beats
    Half,       // h - 2 beats
    Quarter,    // q - 1 beat
    Eighth,     // e - 0.5 beats
    Sixteenth,  // s - 0.25 beats
}

impl Duration {
    /// Duration in beats (quarter note = 1 beat in 4/4 time).
    pub fn beats(&self) -> f32 {
        match self {
            Duration::Whole => 4.0,
            Duration::Half => 2.0,
            Duration::Quarter => 1.0,
            Duration::Eighth => 0.5,
            Duration::Sixteenth => 0.25,
        }
    }

    /// Parse from DSL character.
    pub fn from_char(c: char) -> Option<Self> {
        match c {
            'w' => Some(Duration::Whole),
            'h' => Some(Duration::Half),
            'q' => Some(Duration::Quarter),
            'e' => Some(Duration::Eighth),
            's' => Some(Duration::Sixteenth),
            _ => None,
        }
    }
}

/// A rest (silence) with duration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rest {
    pub duration: Duration,
}

/// A chord — multiple notes played simultaneously.
#[derive(Debug, Clone, PartialEq)]
pub struct Chord {
    pub notes: Vec<u8>,
    pub duration: Duration,
    pub velocity: f32,
}

/// Named note to MIDI note number conversion.
/// Format: NoteNameOctave (e.g., "C4", "F#3", "Bb5")
pub fn note_name_to_midi(name: &str) -> Option<u8> {
    let bytes = name.as_bytes();
    if bytes.is_empty() {
        return None;
    }

    // Parse note letter
    let base = match bytes[0] {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };

    let mut offset = 1;
    let mut semitone_adjust: i8 = 0;

    // Parse accidentals
    if offset < bytes.len() {
        match bytes[offset] {
            b'#' => {
                semitone_adjust = 1;
                offset += 1;
            }
            b'b' => {
                semitone_adjust = -1;
                offset += 1;
            }
            _ => {}
        }
    }

    // Parse octave
    let octave_str = &name[offset..];
    let octave: i8 = octave_str.parse().ok()?;

    // MIDI: C4 = 60
    let midi = (octave + 1) as i16 * 12 + base as i16 + semitone_adjust as i16;
    if midi < 0 || midi > 127 {
        return None;
    }
    Some(midi as u8)
}

/// Parse a common chord symbol into MIDI note numbers.
///
/// Supports: major (C, Cmaj), minor (Cm, Am), 7th (C7, Cm7), maj7, dim, aug.
/// Root is placed at the given octave.
pub fn chord_symbol_to_notes(symbol: &str, octave: u8) -> Option<Vec<u8>> {
    let bytes = symbol.as_bytes();
    if bytes.is_empty() {
        return None;
    }

    // Parse root note letter
    let root_base = match bytes[0] {
        b'C' => 0i8,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };

    let mut offset = 1;
    let mut root_adjust: i8 = 0;
    if offset < bytes.len() {
        match bytes[offset] {
            b'#' => {
                root_adjust = 1;
                offset += 1;
            }
            b'b' => {
                root_adjust = -1;
                offset += 1;
            }
            _ => {}
        }
    }

    let root = (octave as i8 + 1) * 12 + root_base + root_adjust;
    let quality = &symbol[offset..];

    // Intervals from root in semitones
    let intervals: Vec<i8> = match quality {
        "" | "maj" => vec![0, 4, 7],            // Major triad
        "m" | "min" => vec![0, 3, 7],           // Minor triad
        "7" => vec![0, 4, 7, 10],               // Dominant 7th
        "maj7" => vec![0, 4, 7, 11],            // Major 7th
        "m7" | "min7" => vec![0, 3, 7, 10],     // Minor 7th
        "dim" => vec![0, 3, 6],                 // Diminished
        "aug" => vec![0, 4, 8],                 // Augmented
        "sus2" => vec![0, 2, 7],                // Suspended 2nd
        "sus4" => vec![0, 5, 7],                // Suspended 4th
        _ => return None,
    };

    let notes: Vec<u8> = intervals
        .iter()
        .map(|&i| (root + i) as u8)
        .filter(|&n| n <= 127)
        .collect();

    Some(notes)
}

/// Get the frequency of a note name.
pub fn note_name_to_freq(name: &str) -> Option<f32> {
    note_name_to_midi(name).map(midi_to_freq)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_note_name_to_midi() {
        assert_eq!(note_name_to_midi("C4"), Some(60));
        assert_eq!(note_name_to_midi("A4"), Some(69));
        assert_eq!(note_name_to_midi("C#4"), Some(61));
        assert_eq!(note_name_to_midi("Bb3"), Some(58));
    }

    #[test]
    fn test_chord_symbols() {
        let c_major = chord_symbol_to_notes("C", 4).unwrap();
        assert_eq!(c_major, vec![60, 64, 67]);

        let a_minor = chord_symbol_to_notes("Am", 4).unwrap();
        assert_eq!(a_minor, vec![69, 72, 76]);
    }
}
