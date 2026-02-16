/// A timed musical event in a track.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteEvent {
    /// Start time in beats from the beginning of the track.
    pub beat: f32,
    /// Duration in beats.
    pub duration_beats: f32,
    /// MIDI note number (0-127).
    pub note: u8,
    /// Velocity (0.0..1.0).
    pub velocity: f32,
}

/// A control event (e.g., volume change, parameter automation).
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
