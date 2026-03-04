use crate::sequencer::track::Track;

/// Time signature (e.g., 4/4, 3/4, 6/8).
#[derive(Debug, Clone, Copy)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

/// A complete song — multiple tracks with global tempo and time signature.
#[derive(Debug, Clone)]
pub struct Song {
    pub tempo: f32, // BPM
    pub time_signature: TimeSignature,
    pub tracks: Vec<Track>,
    /// Optional key signature label (e.g., "D minor", "G major"). Informational only.
    pub key: Option<String>,
    /// Swing amount: 0.5 = straight, > 0.5 = swing (e.g., 0.55 = light, 0.67 = hard).
    pub swing: f32,
}

impl Song {
    pub fn new(tempo: f32) -> Self {
        Self {
            tempo,
            time_signature: TimeSignature::default(),
            tracks: Vec::new(),
            key: None,
            swing: 0.5,
        }
    }

    pub fn add_track(&mut self, track: Track) {
        self.tracks.push(track);
    }

    /// Total duration in beats (the longest track).
    pub fn duration_beats(&self) -> f32 {
        self.tracks
            .iter()
            .map(|t| t.duration_beats())
            .fold(0.0f32, f32::max)
    }

    /// Total duration in seconds at the current tempo.
    pub fn duration_seconds(&self) -> f32 {
        self.duration_beats() * 60.0 / self.tempo
    }

    /// Convert beats to seconds at the current tempo.
    pub fn beats_to_seconds(&self, beats: f32) -> f32 {
        beats * 60.0 / self.tempo
    }

    /// Convert seconds to beats.
    pub fn seconds_to_beats(&self, seconds: f32) -> f32 {
        seconds * self.tempo / 60.0
    }
}
