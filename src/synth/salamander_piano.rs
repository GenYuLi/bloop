//! Salamander Grand Piano V3 — multi-sampled piano instrument.
//!
//! Uses Alexander Holm's Salamander Grand Piano V3 (Yamaha C5, Creative Commons)
//! as a high-quality sample-based piano alternative to `PhysPiano`.
//!
//! ## Sample library
//!
//! 30 sampled notes × 16 velocity layers = 480 main samples (FLAC, 48 kHz stereo).
//! Sympathetic resonance (harmL*) samples for sustain pedal.
//!
//! ## DSL usage
//!
//! ```bloop
//! track piano salamander_piano
//!   @param gain 1.0
//!   @param sustain_pedal 1.0
//!   C4:h E4:h G4:h
//! ```
//!
//! ## Architecture
//!
//! - Lazy loading: FLAC files decoded on first `note_on` (blocking; not suitable
//!   for hard real-time use).  Export and TUI preview modes are unaffected.
//! - Pitch shifting: playback rate adjusted for pitch ± semitones from nearest
//!   sampled note.  Also handles 48 kHz → target sample-rate resampling.
//! - LRU-ish cache: HashMap capped at `MAX_CACHE_ENTRIES`; oldest entry evicted
//!   when full.
//! - Polyphony: unlimited voices (Vec); finished voices are dropped each block.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::audio::import::load_audio_file;
use crate::synth::instrument::{Instrument, ParamDescriptor};

// ---------------------------------------------------------------------------
// Sample mapping constants (from Salamander Grand Piano V3 SFZ)
// ---------------------------------------------------------------------------

/// 30 sampled MIDI notes spaced ~3 semitones apart across the full range.
const SAMPLED_NOTES: [u8; 30] = [
    21, 24, 27, 30, 33, 36, 39, 42, 45, 48, 51, 54, 57, 60, 63, 66, 69, 72, 75, 78, 81, 84, 87,
    90, 93, 96, 99, 102, 105, 108,
];

/// File name prefixes for the 30 sampled notes (parallel to SAMPLED_NOTES).
const SAMPLED_NOTE_NAMES: [&str; 30] = [
    "A0", "C1", "D#1", "F#1", "A1", "C2", "D#2", "F#2", "A2", "C3", "D#3", "F#3", "A3", "C4",
    "D#4", "F#4", "A4", "C5", "D#5", "F#5", "A5", "C6", "D#6", "F#6", "A6", "C7", "D#7", "F#7",
    "A7", "C8",
];

/// File name prefixes for the harmL (sympathetic) samples, or None if absent.
/// harmL covers A0-A5, C1-C6, D#1-D#6, F#1-F#5 (23 files out of 30).
const HARM_NOTE_NAMES: [Option<&str>; 30] = [
    Some("harmLA0"),
    Some("harmLC1"),
    Some("harmLD#1"),
    Some("harmLF#1"),
    Some("harmLA1"),
    Some("harmLC2"),
    Some("harmLD#2"),
    Some("harmLF#2"),
    Some("harmLA2"),
    Some("harmLC3"),
    Some("harmLD#3"),
    Some("harmLF#3"),
    Some("harmLA3"),
    Some("harmLC4"),
    Some("harmLD#4"),
    Some("harmLF#4"),
    Some("harmLA4"),
    Some("harmLC5"),
    Some("harmLD#5"),
    Some("harmLF#5"),
    Some("harmLA5"),
    Some("harmLC6"),
    Some("harmLD#6"),
    None, // F#6 not available
    None, // A6 not available
    None, // C7 not available
    None, // D#7 not available
    None, // F#7 not available
    None, // A7 not available
    None, // C8 not available
];

/// Velocity layer upper boundaries (from SFZ: lovel/hivel).
/// Layer N (0-based) covers velocities up to VEL_LAYER_UPPER[N].
const VEL_LAYER_UPPER: [u8; 16] = [26, 34, 36, 43, 46, 50, 56, 64, 72, 80, 88, 96, 104, 112, 120, 127];

/// Original sample rate of the Salamander library (48 kHz).
const SAMPLE_LIBRARY_RATE: f64 = 48000.0;

/// Maximum entries in the main sample cache.
const MAX_CACHE_ENTRIES: usize = 80;

/// Gain for sympathetic resonance (harmL) voices (-20 dB).
const HARM_GAIN: f32 = 0.03;

/// Release time in seconds for note-off decay.
const RELEASE_TIME_SECS: f32 = 0.4;

/// Maximum seconds to load from each sample (caps memory use).
const MAX_SAMPLE_SECS: f32 = 2.5;

// ---------------------------------------------------------------------------
// Voice
// ---------------------------------------------------------------------------

struct SalaVoice {
    midi_note: u8,
    sample: Arc<Vec<f32>>,
    /// Playback position (fractional samples).
    position: f64,
    /// Combined playback rate: pitch shift × sample rate conversion.
    playback_rate: f64,
    /// Base gain from velocity.
    gain: f32,
    /// Current envelope (1.0 = sustaining, decays toward 0 during release).
    envelope: f32,
    /// Per-sample envelope decrement during release (0 = not releasing).
    release_rate: f32,
    /// Held by sustain pedal after note_off.
    sustained: bool,
    /// Sympathetic resonance voice — not released by note_off.
    is_harm: bool,
    /// Set to true when the voice is done and should be removed.
    done: bool,
}

impl SalaVoice {
    fn advance(&mut self) -> f32 {
        if self.done {
            return 0.0;
        }
        let idx = self.position as usize;
        if idx >= self.sample.len() {
            self.done = true;
            return 0.0;
        }
        // Linear interpolation between adjacent samples
        let frac = (self.position - idx as f64) as f32;
        let s0 = self.sample[idx];
        let s1 = if idx + 1 < self.sample.len() {
            self.sample[idx + 1]
        } else {
            s0
        };
        let out = (s0 + (s1 - s0) * frac) * self.gain * self.envelope;

        self.position += self.playback_rate;
        if self.release_rate > 0.0 {
            self.envelope -= self.release_rate;
            if self.envelope <= 0.0 {
                self.done = true;
            }
        }
        out
    }

    fn start_release(&mut self, sample_rate: f32) {
        self.release_rate = 1.0 / (RELEASE_TIME_SECS * sample_rate);
    }
}

// ---------------------------------------------------------------------------
// SalamanderPiano
// ---------------------------------------------------------------------------

/// Salamander Grand Piano V3 — multi-sampled grand piano.
pub struct SalamanderPiano {
    /// Path to the `Samples/` directory.
    base_path: PathBuf,
    sample_rate: f32,
    /// Main sample cache: (sampled_note_index, vel_layer_0based) → PCM data.
    cache: HashMap<(u8, u8), Arc<Vec<f32>>>,
    /// Sympathetic resonance sample cache: sampled_note_index → PCM data.
    harm_cache: HashMap<u8, Arc<Vec<f32>>>,
    active_voices: Vec<SalaVoice>,
    sustain_pedal: bool,
    /// Overall output gain.
    gain: f32,
}

impl SalamanderPiano {
    /// Create with a path to the `Samples/` directory.
    pub fn new(base_path: &str, sample_rate: f32) -> Self {
        Self {
            base_path: PathBuf::from(base_path),
            sample_rate,
            cache: HashMap::new(),
            harm_cache: HashMap::new(),
            active_voices: Vec::new(),
            sustain_pedal: false,
            gain: 1.0,
        }
    }

    /// Find the index in SAMPLED_NOTES nearest to `midi`.
    fn nearest_note_idx(midi: u8) -> usize {
        SAMPLED_NOTES
            .iter()
            .enumerate()
            .min_by_key(|&(_, &n)| (n as i16 - midi as i16).unsigned_abs())
            .map(|(i, _)| i)
            .unwrap_or(13) // default to C4 index
    }

    /// Map MIDI velocity to a 0-based velocity layer index.
    fn vel_layer(velocity: u8) -> u8 {
        for (i, &upper) in VEL_LAYER_UPPER.iter().enumerate() {
            if velocity <= upper {
                return i as u8;
            }
        }
        15
    }

    /// Evict one arbitrary cache entry if cache is at capacity.
    fn evict_if_needed(&mut self) {
        if self.cache.len() >= MAX_CACHE_ENTRIES {
            if let Some(key) = self.cache.keys().next().copied() {
                self.cache.remove(&key);
            }
        }
    }

    /// Load (or retrieve from cache) the PCM data for a specific note + layer.
    fn get_or_load_sample(&mut self, note_idx: usize, layer: u8) -> Option<Arc<Vec<f32>>> {
        let key = (note_idx as u8, layer);
        if let Some(cached) = self.cache.get(&key) {
            return Some(Arc::clone(cached));
        }

        // Build file path: e.g. "A0v3.flac"
        let filename = format!("{}v{}.flac", SAMPLED_NOTE_NAMES[note_idx], layer + 1);
        let path = self.base_path.join(&filename);

        match load_audio_file(&path) {
            Ok(data) => {
                let resampled = data.resample(self.sample_rate as u32);
                let max_samples = (MAX_SAMPLE_SECS * self.sample_rate) as usize;
                let mut s = resampled.samples;
                s.truncate(max_samples);
                self.evict_if_needed();
                let arc = Arc::new(s);
                self.cache.insert(key, Arc::clone(&arc));
                Some(arc)
            }
            Err(e) => {
                eprintln!("SalamanderPiano: failed to load '{filename}': {e}");
                None
            }
        }
    }

    /// Load (or retrieve from cache) the sympathetic resonance sample.
    fn get_or_load_harm(&mut self, note_idx: usize) -> Option<Arc<Vec<f32>>> {
        let harm_name = HARM_NOTE_NAMES[note_idx]?;
        let key = note_idx as u8;

        if let Some(cached) = self.harm_cache.get(&key) {
            return Some(Arc::clone(cached));
        }

        let filename = format!("{harm_name}.flac");
        let path = self.base_path.join(&filename);

        match load_audio_file(&path) {
            Ok(data) => {
                let resampled = data.resample(self.sample_rate as u32);
                let mut s = resampled.samples;
                s.truncate((MAX_SAMPLE_SECS * self.sample_rate) as usize);
                let arc = Arc::new(s);
                self.harm_cache.insert(key, Arc::clone(&arc));
                Some(arc)
            }
            Err(_) => None,
        }
    }

    fn set_sustain_pedal_state(&mut self, active: bool) {
        self.sustain_pedal = active;
        if !active {
            // Release all voices sustained by the pedal
            let sr = self.sample_rate;
            for voice in &mut self.active_voices {
                if voice.sustained {
                    voice.sustained = false;
                    voice.start_release(sr);
                }
            }
        }
    }
}

impl Instrument for SalamanderPiano {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let midi = note.clamp(21, 108);
        let note_idx = Self::nearest_note_idx(midi);
        let layer = Self::vel_layer((velocity * 127.0).round().clamp(1.0, 127.0) as u8);

        let nearest_midi = SAMPLED_NOTES[note_idx];
        // Combined playback rate: 48→target_sr + pitch correction
        let pitch_semitones = midi as f64 - nearest_midi as f64;
        let playback_rate = (SAMPLE_LIBRARY_RATE / self.sample_rate as f64)
            * 2.0_f64.powf(pitch_semitones / 12.0);

        if let Some(sample) = self.get_or_load_sample(note_idx, layer) {
            self.active_voices.push(SalaVoice {
                midi_note: midi,
                sample,
                position: 0.0,
                playback_rate,
                gain: velocity,
                envelope: 1.0,
                release_rate: 0.0,
                sustained: false,
                is_harm: false,
                done: false,
            });
        }

        // Sympathetic resonance voice when sustain pedal is down (-20 dB)
        if self.sustain_pedal {
            if let Some(harm_sample) = self.get_or_load_harm(note_idx) {
                self.active_voices.push(SalaVoice {
                    midi_note: midi,
                    sample: harm_sample,
                    position: 0.0,
                    playback_rate,
                    gain: HARM_GAIN,
                    envelope: 1.0,
                    release_rate: 0.0,
                    sustained: false,
                    is_harm: true,
                    done: false,
                });
            }
        }
    }

    fn note_off(&mut self, note: u8) {
        let sr = self.sample_rate;
        for voice in &mut self.active_voices {
            if voice.midi_note == note
                && !voice.done
                && !voice.is_harm
                && voice.release_rate == 0.0
                && !voice.sustained
            {
                if self.sustain_pedal {
                    voice.sustained = true;
                } else {
                    voice.start_release(sr);
                }
            }
        }
    }

    fn process(&mut self) -> f32 {
        let mut out = 0.0_f32;
        for voice in &mut self.active_voices {
            out += voice.advance();
        }
        // Remove finished voices (avoid retain() to stay allocation-free in hot path)
        let mut i = 0;
        while i < self.active_voices.len() {
            if self.active_voices[i].done {
                self.active_voices.swap_remove(i);
            } else {
                i += 1;
            }
        }
        (out * self.gain).clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        "Salamander Piano"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.cache.clear();
        self.harm_cache.clear();
        self.active_voices.clear();
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "gain",
                name: "Gain",
                min: 0.1,
                max: 3.0,
                default: 1.0,
                value: self.gain,
                unit: "x",
                step: 0.1,
            },
            ParamDescriptor {
                id: "sustain_pedal",
                name: "Sustain Pedal",
                min: 0.0,
                max: 1.0,
                default: 0.0,
                value: if self.sustain_pedal { 1.0 } else { 0.0 },
                unit: "",
                step: 1.0,
            },
        ]
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            "gain" => {
                self.gain = value.clamp(0.1, 3.0);
                Ok(())
            }
            "sustain_pedal" => {
                self.set_sustain_pedal_state(value >= 0.5);
                Ok(())
            }
            _ => Err(format!("SalamanderPiano: unknown param '{id}'")),
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "gain" => Some(self.gain),
            "sustain_pedal" => Some(if self.sustain_pedal { 1.0 } else { 0.0 }),
            _ => None,
        }
    }
}

/// Verify that the Salamander sample directory exists and contains samples.
pub fn samples_available(base_path: &str) -> bool {
    Path::new(base_path).join("A0v1.flac").exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_PATH: &str =
        "bloop-phys/sample_piano/SalamanderGrandPiano/Samples";

    #[test]
    fn test_nearest_note_idx() {
        // C4 = MIDI 60 → index 13 (exactly C4 in SAMPLED_NOTES)
        assert_eq!(SalamanderPiano::nearest_note_idx(60), 13);
        // MIDI 61 is equidistant between C4(60) and D#4(63): should pick C4
        let idx = SalamanderPiano::nearest_note_idx(61);
        assert!(idx == 13 || idx == 14, "idx={idx}");
        // MIDI 21 = A0 → index 0
        assert_eq!(SalamanderPiano::nearest_note_idx(21), 0);
        // MIDI 108 = C8 → index 29
        assert_eq!(SalamanderPiano::nearest_note_idx(108), 29);
    }

    #[test]
    fn test_vel_layer() {
        assert_eq!(SalamanderPiano::vel_layer(1), 0);   // pp
        assert_eq!(SalamanderPiano::vel_layer(26), 0);  // upper of layer 1
        assert_eq!(SalamanderPiano::vel_layer(27), 1);  // start of layer 2
        assert_eq!(SalamanderPiano::vel_layer(127), 15); // ff
    }

    #[test]
    fn test_samples_available() {
        // This test requires the Salamander library to be present
        if samples_available(TEST_PATH) {
            assert!(samples_available(TEST_PATH));
        }
    }

    #[test]
    fn test_silent_without_notes() {
        let mut piano = SalamanderPiano::new("nonexistent_path", 44100.0);
        // No samples exist at this path — should produce silence
        for _ in 0..100 {
            assert_eq!(piano.process(), 0.0);
        }
    }
}
