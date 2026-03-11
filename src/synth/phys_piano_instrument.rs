//! Physical-model piano instrument wrapper.
//!
//! Wraps `phys_piano::PianoModel` (from the bloop-phys research workspace) to
//! implement the Bloop `Instrument` trait. Provides a drop-in piano replacement
//! driven by a full physical model:
//!
//! - Hertzian hammer ODE (Velocity Verlet)
//! - DWGS stiff string with Thiran allpass dispersion + fractional delay
//! - Scattering-matrix coupled strings (dual-decay + detuning)
//! - Wogram-based modal soundboard (12 modes)
//! - SympatheticStrings: 12 resonators activated by sustain pedal
//! - HammerSamples: sample-based key click from Salamander rel1-rel88.flac
//!   (if found at the well-known path; falls back to LCG noise click otherwise)
//!
//! ## DSL usage
//!
//! ```bloop
//! track phys_piano
//!   @param gain 1.0
//!   @param sustain_pedal 1.0
//!   C4:q E4:q G4:q
//! ```

use std::path::Path;
use std::sync::Arc;

use phys_piano::piano::PianoModel;

use crate::audio::import::load_audio_file;
use crate::dsp::filter::BiquadFilter;
use crate::synth::instrument::{Instrument, ParamDescriptor};

// ---------------------------------------------------------------------------
// HammerSamples — sample-based key-click noise
// ---------------------------------------------------------------------------

/// Maximum concurrent hammer sample voices.
const MAX_HAMMER_VOICES: usize = 4;

/// Gain applied to hammer sample playback (relative to full-scale).
/// Keeps the click subtle relative to the piano string output.
const HAMMER_SAMPLE_GAIN: f32 = 0.07;

/// Maximum duration to load from each rel*.flac (seconds).
/// Rel samples are typically ~400ms; we truncate to 500ms to cap memory.
const HAMMER_SAMPLE_MAX_SECS: f32 = 0.5;

/// Known path to Salamander Grand Piano hammer release samples.
const SALAMANDER_SAMPLES_PATH: &str =
    "bloop-phys/sample_piano/SalamanderGrandPiano/Samples";

/// A single active hammer-noise playback voice.
struct HammerVoice {
    sample: Arc<Vec<f32>>,
    position: usize,
    gain: f32,
}

/// Sample-based hammer mechanism noise (replaces the LCG key-click in phys-piano).
///
/// Loads `rel1.flac`–`rel88.flac` from the Salamander sample library.
/// MIDI note 21 → `rel1.flac`, …, MIDI 108 → `rel88.flac`.
/// Samples are resampled to the instrument sample rate and truncated to 500ms.
struct HammerSamples {
    /// Index 0–87 → MIDI 21–108.  `None` if a file was missing or failed.
    samples: Vec<Option<Arc<Vec<f32>>>>,
    active_voices: Vec<HammerVoice>,
}

impl HammerSamples {
    /// Try to load all 88 hammer samples from the well-known Salamander path.
    ///
    /// Returns `None` if the directory does not exist.  Missing individual
    /// files within the directory are silently skipped (stored as `None`).
    fn try_load(sample_rate: f32) -> Option<Self> {
        let base = Path::new(SALAMANDER_SAMPLES_PATH);
        if !base.join("rel1.flac").exists() {
            return None;
        }
        Some(Self::load(base, sample_rate))
    }

    fn load(base: &Path, sample_rate: f32) -> Self {
        let max_samples = (HAMMER_SAMPLE_MAX_SECS * sample_rate) as usize;
        let mut samples = Vec::with_capacity(88);

        for i in 1..=88usize {
            let path = base.join(format!("rel{i}.flac"));
            let entry = match load_audio_file(&path) {
                Ok(data) => {
                    let resampled = data.resample(sample_rate as u32);
                    let mut s = resampled.samples;
                    s.truncate(max_samples);
                    Some(Arc::new(s))
                }
                Err(_) => None,
            };
            samples.push(entry);
        }

        Self {
            samples,
            active_voices: Vec::with_capacity(MAX_HAMMER_VOICES),
        }
    }

    /// Trigger playback of the hammer sample for `midi_note`.
    ///
    /// Called from `note_on()` (not the audio hot path), so allocation is fine.
    fn trigger(&mut self, midi_note: u8, velocity: f32) {
        let idx = midi_note.saturating_sub(21) as usize;
        if let Some(Some(sample)) = self.samples.get(idx) {
            // Evict oldest voice if at capacity
            if self.active_voices.len() >= MAX_HAMMER_VOICES {
                self.active_voices.remove(0);
            }
            self.active_voices.push(HammerVoice {
                sample: Arc::clone(sample),
                position: 0,
                gain: velocity * HAMMER_SAMPLE_GAIN,
            });
        }
    }

    /// Mix all active hammer voices into one sample.
    ///
    /// Hot path: no allocation.  Finished voices are removed via swap_remove.
    #[inline]
    fn process_one(&mut self) -> f32 {
        let mut out = 0.0_f32;
        let mut i = 0;
        while i < self.active_voices.len() {
            let v = &mut self.active_voices[i];
            if v.position < v.sample.len() {
                out += v.sample[v.position] * v.gain;
                v.position += 1;
                i += 1;
            } else {
                self.active_voices.swap_remove(i);
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// PhysPianoInstrument
// ---------------------------------------------------------------------------

/// Presence EQ center frequency.
///
/// A peaking bell at 3 kHz targets the piano's key "clarity" band — the
/// 10th–12th harmonics of mid-register notes — giving crisp attack definition
/// without the broad midrange plateau of a 600 Hz high-shelf that tends to
/// produce a harsh, nasal coloration.
const PRESENCE_HZ: f32 = 3000.0;

/// Presence EQ Q factor. 1.0 gives roughly a 2-octave bandwidth (1.5–6 kHz),
/// wide enough to cover the harmonic series without a narrow resonant peak.
const PRESENCE_Q: f32 = 1.0;

/// Presence EQ gain in dB. +7 dB raises the clarity band into natural balance
/// with the fundamental while keeping the boost musical rather than clinical.
const PRESENCE_DB: f32 = 5.0;

/// Physical-model piano instrument.
pub struct PhysPianoInstrument {
    model: PianoModel,
    sample_rate: f32,
    /// Fine-tune output gain (separate from PianoModel's internal OUTPUT_GAIN).
    gain: f32,
    /// Current sustain pedal state (mirrored from model for params reporting).
    sustain_pedal: bool,
    /// Current una corda state (mirrored from model for params reporting).
    una_corda: bool,
    /// Sample-based hammer click (loaded from Salamander if available).
    hammer_samples: Option<HammerSamples>,
    /// Output presence EQ: peaking bell at 3 kHz for piano clarity/crispness.
    presence_eq: BiquadFilter,
}

impl PhysPianoInstrument {
    pub fn new(sample_rate: f32) -> Self {
        let mut model = PianoModel::new(sample_rate as f64);
        let hammer_samples = HammerSamples::try_load(sample_rate);

        // Disable phys-piano's LCG key-click when sample-based sounds are available.
        // The damper thump (note_off) is unaffected.
        if hammer_samples.is_some() {
            model.set_key_click_enabled(false);
        }

        Self {
            model,
            sample_rate,
            gain: 1.0,
            sustain_pedal: false,
            una_corda: false,
            hammer_samples,
            presence_eq: BiquadFilter::new_peaking(PRESENCE_HZ, PRESENCE_Q, PRESENCE_DB, sample_rate),
        }
    }
}

impl Instrument for PhysPianoInstrument {
    fn note_on(&mut self, note: u8, velocity: f32) {
        // Trigger sample-based click before model note_on
        if let Some(hs) = &mut self.hammer_samples {
            hs.trigger(note, velocity);
        }
        // Bloop velocity is 0.0–1.0; PianoModel expects 0–127
        let vel = (velocity * 127.0).round().clamp(0.0, 127.0) as u8;
        self.model.note_on(note, vel);
    }

    fn note_off(&mut self, note: u8) {
        self.model.note_off(note);
    }

    fn process(&mut self) -> f32 {
        let mut out = self.model.process_one() as f32 * self.gain;
        if let Some(hs) = &mut self.hammer_samples {
            out += hs.process_one();
        }
        // Presence boost: add piano clarity/crispness at 3 kHz
        out = self.presence_eq.process(out);
        // Tanh soft saturation with 4× headroom: transparent up to amplitude 2.0
        // (single notes rarely exceed 0.5), gracefully limits loud chords without
        // creating harmonic distortion artifacts that skew the spectral centroid.
        // Scale 0.25×/4× gives less than 0.4% THD at amplitude 1.0.
        (out * 0.25).tanh() * 4.0
    }

    fn name(&self) -> &str {
        "PhysPiano"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        // Recreate the model and reload hammer samples at the new rate.
        // Note: this clears all active voices, so only call before playback.
        self.model = PianoModel::new(rate as f64);
        self.hammer_samples = HammerSamples::try_load(rate);
        self.presence_eq = BiquadFilter::new_peaking(PRESENCE_HZ, PRESENCE_Q, PRESENCE_DB, rate);
        if self.hammer_samples.is_some() {
            self.model.set_key_click_enabled(false);
        }
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "gain",
                name: "Gain",
                min: 0.1,
                max: 5.0,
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
            ParamDescriptor {
                id: "una_corda",
                name: "Una Corda",
                min: 0.0,
                max: 1.0,
                default: 0.0,
                value: if self.una_corda { 1.0 } else { 0.0 },
                unit: "",
                step: 1.0,
            },
        ]
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            "gain" => {
                self.gain = value.clamp(0.1, 5.0);
                Ok(())
            }
            "sustain_pedal" => {
                let active = value >= 0.5;
                self.sustain_pedal = active;
                self.model.set_sustain_pedal(active);
                Ok(())
            }
            "una_corda" => {
                let active = value >= 0.5;
                self.una_corda = active;
                self.model.set_una_corda(active);
                Ok(())
            }
            _ => Err(format!("PhysPiano: unknown param '{id}'")),
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "gain" => Some(self.gain),
            "sustain_pedal" => Some(if self.sustain_pedal { 1.0 } else { 0.0 }),
            "una_corda" => Some(if self.una_corda { 1.0 } else { 0.0 }),
            _ => None,
        }
    }
}
