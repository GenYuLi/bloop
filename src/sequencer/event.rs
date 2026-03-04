/// Slide type for portamento/glissando.
#[derive(Debug, Clone, PartialEq)]
pub enum SlideType {
    /// Discrete glissando — passes through every semitone.
    Glissando,
    /// Smooth portamento — continuous pitch bend.
    Portamento,
}

/// Vibrato modulation parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct VibratoParams {
    /// Rate in Hz (typically 5–7 Hz).
    pub rate_hz: f32,
    /// Depth in cents (typically 10–35 cents).
    pub depth_cents: f32,
}

/// A timed musical note event in a track.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteEvent {
    /// Start time in beats from the beginning of the track.
    pub beat: f32,
    /// Duration in beats.
    pub duration_beats: f32,
    /// MIDI note number (0–127).
    pub note: u8,
    /// Velocity (0.0..1.0).
    pub velocity: f32,

    // --- Expressive / Phase 2 fields (all optional, zero breaking changes) ---

    /// Slide/portamento target note. If set, pitch glides from `note` to `target_note`.
    pub target_note: Option<u8>,
    /// Type of slide (discrete or smooth).
    pub slide_type: Option<SlideType>,
    /// Vibrato applied during this note.
    pub vibrato: Option<VibratoParams>,
    /// Pitch bend in semitones applied to this note (e.g. `bend(+2)`).
    pub bend_semitones: Option<f32>,
    /// Roll: number of equal subdivisions within the note duration.
    pub roll_subdivisions: Option<u8>,
}

impl NoteEvent {
    /// Create a plain note event with no expressive modifiers.
    pub fn new(beat: f32, duration_beats: f32, note: u8, velocity: f32) -> Self {
        Self {
            beat,
            duration_beats,
            note,
            velocity,
            target_note: None,
            slide_type: None,
            vibrato: None,
            bend_semitones: None,
            roll_subdivisions: None,
        }
    }
}

/// All event types that can appear on a track timeline.
#[derive(Debug, Clone, PartialEq)]
pub enum TrackEvent {
    /// A note-on / note-off pair.
    Note(NoteEvent),

    /// Instant parameter change at a specific beat.
    ParamChange {
        beat: f32,
        param: String,
        value: f32,
    },

    /// Instant pitch-bend change (±semitones).
    PitchBend {
        beat: f32,
        /// Signed semitones (e.g. +2.0, -1.5).
        semitones: f32,
    },

    /// Linear parameter ramp between two beats.
    ParamRamp {
        start_beat: f32,
        end_beat: f32,
        param: String,
        start_value: f32,
        end_value: f32,
    },
}

impl TrackEvent {
    /// Start beat of this event.
    pub fn beat(&self) -> f32 {
        match self {
            TrackEvent::Note(n) => n.beat,
            TrackEvent::ParamChange { beat, .. } => *beat,
            TrackEvent::PitchBend { beat, .. } => *beat,
            TrackEvent::ParamRamp { start_beat, .. } => *start_beat,
        }
    }

    /// Returns the inner NoteEvent if this is a Note variant.
    pub fn as_note(&self) -> Option<&NoteEvent> {
        if let TrackEvent::Note(n) = self {
            Some(n)
        } else {
            None
        }
    }
}

/// A control event (legacy — kept for compatibility, currently unused in Player).
#[derive(Debug, Clone, PartialEq)]
pub struct ControlEvent {
    /// Time in beats.
    pub beat: f32,
    /// Control type.
    pub control: ControlType,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlType {
    Volume(f32),
    Tempo(f32),
}
