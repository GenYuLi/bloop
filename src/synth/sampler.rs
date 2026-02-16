use crate::synth::instrument::Instrument;

/// Maximum number of simultaneous sample playback voices.
const MAX_VOICES: usize = 8;

/// Playback mode for a sample voice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayMode {
    /// Play once then stop.
    OneShot,
    /// Loop continuously.
    Loop,
}

/// A single playback voice within the sampler.
struct SampleVoice {
    note: u8,
    velocity: f32,
    /// Current playback position (fractional for pitch shifting)
    position: f64,
    /// Playback speed ratio (1.0 = original pitch, 2.0 = octave up)
    speed: f64,
    active: bool,
    mode: PlayMode,
}

/// Sample-based instrument that plays loaded audio clips.
///
/// Features:
/// - Pitch shifting via playback speed (note-based)
/// - Velocity sensitivity
/// - One-shot and loop modes
/// - Up to 8 simultaneous voices
///
/// The reference note (root_note) defines which MIDI note plays
/// the sample at its original pitch.
pub struct Sampler {
    /// The audio data (mono f32 samples)
    samples: Vec<f32>,
    /// Sample rate of the loaded audio
    sample_rate: f32,
    /// The MIDI note at which the sample plays at original pitch
    root_note: u8,
    /// Default play mode
    play_mode: PlayMode,
    /// Active playback voices
    voices: Vec<SampleVoice>,
    /// Display name
    display_name: String,
}

impl Sampler {
    /// Create a new sampler with the given audio data.
    ///
    /// - `samples`: mono f32 PCM data
    /// - `sample_rate`: sample rate of the audio
    /// - `root_note`: MIDI note for original pitch (default: 60 = C4)
    pub fn new(samples: Vec<f32>, sample_rate: f32, root_note: u8) -> Self {
        Self {
            samples,
            sample_rate,
            root_note,
            play_mode: PlayMode::OneShot,
            voices: Vec::with_capacity(MAX_VOICES),
            display_name: "Sampler".to_string(),
        }
    }

    /// Set the display name.
    pub fn set_name(&mut self, name: String) {
        self.display_name = name;
    }

    /// Set the default play mode.
    pub fn set_play_mode(&mut self, mode: PlayMode) {
        self.play_mode = mode;
    }

    /// Get the duration of the loaded sample in seconds.
    pub fn duration(&self) -> f32 {
        self.samples.len() as f32 / self.sample_rate
    }

    fn find_voice_for_note(&self, note: u8) -> Option<usize> {
        self.voices.iter().position(|v| v.active && v.note == note)
    }

    fn find_or_steal_voice(&mut self) -> usize {
        // Find an inactive voice
        if let Some(idx) = self.voices.iter().position(|v| !v.active) {
            return idx;
        }
        // Add a new voice if under limit
        if self.voices.len() < MAX_VOICES {
            self.voices.push(SampleVoice {
                note: 0,
                velocity: 0.0,
                position: 0.0,
                speed: 1.0,
                active: false,
                mode: PlayMode::OneShot,
            });
            return self.voices.len() - 1;
        }
        // Steal the oldest voice (highest position)
        self.voices
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.position.partial_cmp(&b.position).unwrap())
            .map(|(i, _)| i)
            .unwrap_or(0)
    }
}

impl Instrument for Sampler {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let idx = self.find_or_steal_voice();

        // Calculate playback speed based on note difference from root
        // Each semitone = 2^(1/12) speed change
        let semitone_diff = note as f64 - self.root_note as f64;
        let speed = 2.0f64.powf(semitone_diff / 12.0);

        if idx < self.voices.len() {
            self.voices[idx] = SampleVoice {
                note,
                velocity,
                position: 0.0,
                speed,
                active: true,
                mode: self.play_mode,
            };
        }
    }

    fn note_off(&mut self, note: u8) {
        if let Some(idx) = self.find_voice_for_note(note) {
            // For one-shot, let it finish naturally
            // For loop, stop immediately
            if self.voices[idx].mode == PlayMode::Loop {
                self.voices[idx].active = false;
            }
        }
    }

    fn process(&mut self) -> f32 {
        if self.samples.is_empty() {
            return 0.0;
        }

        let mut out = 0.0;
        let len = self.samples.len();

        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }

            let pos = voice.position;
            let idx = pos.floor() as usize;

            if idx >= len {
                match voice.mode {
                    PlayMode::OneShot => {
                        voice.active = false;
                        continue;
                    }
                    PlayMode::Loop => {
                        voice.position = 0.0;
                        continue;
                    }
                }
            }

            // Linear interpolation between adjacent samples
            let frac = (pos - idx as f64) as f32;
            let s0 = self.samples[idx];
            let s1 = if idx + 1 < len {
                self.samples[idx + 1]
            } else {
                s0
            };
            let sample = s0 * (1.0 - frac) + s1 * frac;

            out += sample * voice.velocity;
            voice.position += voice.speed;
        }

        out.clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        &self.display_name
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
    }
}
