//! Complete piano model: assembles all components.
//!
//! Signal flow:
//!   NoteOn(velocity) → HammerODE → StiffString(DWGS) → CoupledStrings
//!                                                       → SympatheticStrings (sustain pedal)
//!                                                       → [Soundboard — Phase C]
//!                                                       → Output
//!
//! This module provides:
//! - `PianoModel`: Full 88-key piano (allocates on demand)
//! - `render_note()`: Render a single note to audio buffer
//!
//! Parameters loaded from research/parameters/piano_strings.json.

use phys_core::biquad::Biquad;

use crate::action_noise::ActionNoise;
use crate::coupled_strings::{CoupledParams, CoupledStrings};
use crate::hammer::HammerParams;
use crate::soundboard::Soundboard;
use crate::string_model::StringParams;
use crate::sympathetic::SympatheticStrings;

/// Output gain normalization (empirical).
const OUTPUT_GAIN: f64 = 5000.0;

/// Minimum MIDI note (A0 = 21).
const MIN_MIDI: u8 = 21;

/// Maximum MIDI note (C8 = 108).
const MAX_MIDI: u8 = 108;

/// Get number of unison strings for a MIDI note.
fn num_unison_for_midi(midi: u8) -> usize {
    match midi {
        21..=35 => 1, // A0 to B1: single string (wound bass)
        36..=44 => 2, // C2 to G#2: double strings (transition)
        _ => 3,       // A2 to C8: triple strings
    }
}

/// Whether a note has a damper.
fn has_damper(midi: u8) -> bool {
    // Top ~1.5 octaves have no damper (strings ring freely)
    midi < 90 // roughly F#6 and below
}

/// Build CoupledParams for a given MIDI note.
pub fn params_for_note(midi: u8) -> CoupledParams {
    CoupledParams {
        string_params: StringParams::for_midi_note(midi),
        hammer_params: HammerParams::for_midi_note(midi),
        num_unison: num_unison_for_midi(midi),
        has_damper: has_damper(midi),
        detune_cents: crate::coupled_strings::DEFAULT_UNISON_DETUNE_CENTS,
        bridge_ratio: crate::coupled_strings::DEFAULT_BRIDGE_IMPEDANCE_RATIO,
        preemph_gain_db: crate::coupled_strings::DEFAULT_PREEMPH_GAIN_DB,
    }
}

/// A single active piano voice.
struct Voice {
    key: CoupledStrings,
    midi_note: u8,
    active: bool,
    /// True when note_off was received but the sustain pedal is holding
    /// this voice open. Released when the pedal is lifted.
    sustained: bool,
}

/// Complete piano model.
///
/// Allocates voices on demand. Each NoteOn creates a voice for that key.
/// All voices share a single `Soundboard` (physically correct: one soundboard
/// driven by all strings through the bridge) and a `SympatheticStrings`
/// unit that activates when the sustain pedal is down.
///
/// Body filter cutoff (Hz). Real piano cabinets naturally attenuate
/// above ~7 kHz. A higher cutoff preserves the crisp attack and upper
/// harmonics that distinguish piano from muffled keyboard sounds.
const BODY_FILTER_CUTOFF: f64 = 7000.0;

pub struct PianoModel {
    /// Active voices.
    voices: Vec<Voice>,
    /// Shared soundboard (modal synthesis).
    soundboard: Soundboard,
    /// Global body/cabinet lowpass — softens high frequencies.
    body_filter: Biquad,
    /// Action noise: key click (note_on) and damper thump (note_off).
    action_noise: ActionNoise,
    /// Sympathetic resonance (pedal-activated string coupling).
    sympathetic: SympatheticStrings,
    /// Sample rate.
    sample_rate: f64,
    /// Output gain.
    gain: f64,
    /// Whether the sustain pedal is depressed.
    sustain_pedal: bool,
    /// Whether the una corda (soft) pedal is depressed.
    una_corda: bool,
    /// Whether the key-click noise burst fires on note_on.
    /// Can be disabled by the host layer (e.g. bloop) when sample-based
    /// hammer sounds are preferred.
    key_click_enabled: bool,
}

impl PianoModel {
    /// Create a new piano model.
    pub fn new(sample_rate: f64) -> Self {
        // Q=0.5 gives gentle shelving rolloff without any resonant peak
        let body_filter = Biquad::lowpass(BODY_FILTER_CUTOFF, 0.5, sample_rate);
        Self {
            voices: Vec::new(),
            soundboard: Soundboard::new(sample_rate),
            body_filter,
            action_noise: ActionNoise::new(sample_rate),
            sympathetic: SympatheticStrings::new(sample_rate),
            sample_rate,
            gain: OUTPUT_GAIN,
            sustain_pedal: false,
            una_corda: false,
            key_click_enabled: true,
        }
    }

    /// Trigger a note.
    ///
    /// If `una_corda` is active, reduces unison string count and softens
    /// the hammer felt to simulate the soft pedal.
    pub fn note_on(&mut self, midi: u8, velocity: u8) {
        let params = params_for_note(midi.clamp(MIN_MIDI, MAX_MIDI));
        self.note_on_with_params(midi, velocity, &params);
    }

    /// Trigger a note with explicit physical parameters (calibration path:
    /// the optimizer proposes per-note parameters instead of the built-in
    /// `params_for_note` interpolation).
    pub fn note_on_with_params(&mut self, midi: u8, velocity: u8, params: &CoupledParams) {
        let midi = midi.clamp(MIN_MIDI, MAX_MIDI);
        let mut params = params.clone();

        if self.una_corda {
            // Una corda: lift one string off the hammer path
            params.num_unison = params.num_unison.saturating_sub(1).max(1);
            // Slight hammer-position shift (lighter contact)
            params.hammer_params.strike_ratio = (params.hammer_params.strike_ratio + 0.02).min(0.5);
            // Softer felt compresses less → lower stiffness
            params.hammer_params.stiffness *= 0.85;
        }

        let mut key = CoupledStrings::new(&params, self.sample_rate);
        key.note_on(velocity);

        if self.key_click_enabled {
            // Key click: mechanical hammer noise scaled by velocity
            self.action_noise.note_on(velocity);
        }

        self.voices.push(Voice {
            key,
            midi_note: midi,
            active: true,
            sustained: false,
        });
    }

    /// Release a note.
    ///
    /// If the sustain pedal is active, the voice is marked `sustained` rather
    /// than immediately damped. Actual damping occurs when the pedal is lifted.
    pub fn note_off(&mut self, midi: u8) {
        for voice in &mut self.voices {
            if voice.midi_note == midi && voice.active && !voice.sustained {
                if self.sustain_pedal {
                    voice.sustained = true;
                } else {
                    voice.key.note_off();
                }
            }
        }
        // Damper thump only when the string is actually being damped
        if has_damper(midi) && !self.sustain_pedal {
            self.action_noise.note_off();
        }
    }

    /// Process one sample.
    ///
    /// All voices produce bridge forces which are summed and routed through
    /// sympathetic resonance and then the shared soundboard (modal synthesis)
    /// before output.
    #[inline]
    pub fn process_one(&mut self) -> f64 {
        let mut bridge_sum = 0.0;
        for voice in &mut self.voices {
            if voice.active {
                let bridge_force = voice.key.process_one();
                bridge_sum += bridge_force;
                if !voice.key.is_active() {
                    voice.active = false;
                }
            }
        }

        // Clean up finished voices periodically
        self.voices.retain(|v| v.active);

        // Inject action noise (key click / damper thump) into the bridge signal.
        bridge_sum += self.action_noise.process_one();

        // Sympathetic string resonance (pedal halo)
        bridge_sum += self.sympathetic.process_one(bridge_sum);

        // Route summed bridge force through soundboard
        let after_soundboard = self.soundboard.process_one(bridge_sum);
        // Body filter: gentle high-freq rolloff for warmth
        let output = self.body_filter.process(after_soundboard);
        output * self.gain
    }

    // -----------------------------------------------------------------------
    // Pedal controls
    // -----------------------------------------------------------------------

    /// Engage or release the sustain (damper) pedal.
    ///
    /// When released, all voices that were being held by the pedal have their
    /// dampers lowered (note_off called).
    pub fn set_sustain_pedal(&mut self, active: bool) {
        let was_active = self.sustain_pedal;
        self.sustain_pedal = active;
        self.sympathetic.set_pedal(active);

        // On release: apply dampers to all sustained voices
        if was_active && !active {
            for voice in &mut self.voices {
                if voice.sustained {
                    voice.key.note_off();
                    voice.sustained = false;
                }
            }
        }
    }

    /// Engage or release the una corda (soft) pedal.
    ///
    /// Only affects newly triggered notes; currently sustaining voices are
    /// unchanged.
    pub fn set_una_corda(&mut self, active: bool) {
        self.una_corda = active;
    }

    /// Enable or disable the key-click noise burst on note_on.
    ///
    /// When the host layer provides sample-based hammer sounds (e.g.
    /// `PhysPianoInstrument` with `HammerSamples`), disable the LCG-based
    /// key click here to avoid doubling the attack transient. The damper
    /// thump on note_off is unaffected.
    pub fn set_key_click_enabled(&mut self, enabled: bool) {
        self.key_click_enabled = enabled;
    }

    // -----------------------------------------------------------------------
    // Utility
    // -----------------------------------------------------------------------

    /// Set output gain.
    pub fn set_gain(&mut self, gain: f64) {
        self.gain = gain;
    }

    /// Number of currently active voices.
    pub fn active_voices(&self) -> usize {
        self.voices.len()
    }

    /// Clear all voices and reset soundboard.
    pub fn clear(&mut self) {
        self.voices.clear();
        self.soundboard.reset();
        self.body_filter.reset();
        self.action_noise.reset();
        self.sympathetic.reset();
        self.sustain_pedal = false;
        self.una_corda = false;
    }
}

/// Render a single note to an audio buffer.
///
/// - `midi`: MIDI note number (21–108)
/// - `velocity`: MIDI velocity (1–127)
/// - `duration_secs`: How long the key is held (note-on duration)
/// - `tail_secs`: Additional time after note-off for decay
/// - `sample_rate`: Sample rate in Hz
///
/// Returns: Audio buffer as Vec<f64>, normalized to [-1, 1].
pub fn render_note(
    midi: u8,
    velocity: u8,
    duration_secs: f64,
    tail_secs: f64,
    sample_rate: f64,
) -> Vec<f64> {
    let mut piano = PianoModel::new(sample_rate);
    piano.note_on(midi, velocity);

    let on_samples = (duration_secs * sample_rate) as usize;
    let tail_samples = (tail_secs * sample_rate) as usize;
    let total = on_samples + tail_samples;

    let mut buffer = Vec::with_capacity(total);
    for i in 0..total {
        if i == on_samples {
            piano.note_off(midi);
        }
        buffer.push(piano.process_one());
    }

    // Normalize to [-1, 1]
    let peak = buffer.iter().map(|s| s.abs()).fold(0.0_f64, f64::max);
    if peak > 1e-10 {
        let scale = 0.9 / peak;
        for s in &mut buffer {
            *s *= scale;
        }
    }

    buffer
}

/// Render a single note with explicit physical parameters and NO
/// normalization — the calibration entry point (design C0.1).
///
/// Peak-normalizing (as `render_note` does) destroys absolute level, so
/// hammer-force scaling could never be fitted; calibration instead
/// absorbs level into an explicit gain dimension. Deterministic: a fresh
/// `PianoModel` per call, and all noise sources are fixed-seed LCGs.
pub fn render_note_raw(
    midi: u8,
    velocity: u8,
    duration_secs: f64,
    tail_secs: f64,
    sample_rate: f64,
    params: &CoupledParams,
) -> Vec<f64> {
    let mut piano = PianoModel::new(sample_rate);
    piano.note_on_with_params(midi, velocity, params);

    let on_samples = (duration_secs * sample_rate) as usize;
    let total = on_samples + (tail_secs * sample_rate) as usize;
    let mut buffer = Vec::with_capacity(total);
    for i in 0..total {
        if i == on_samples {
            piano.note_off(midi);
        }
        buffer.push(piano.process_one());
    }
    buffer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_note_raw_is_deterministic_and_unnormalized() {
        let params = params_for_note(60);
        let a = render_note_raw(60, 80, 0.3, 0.2, 44100.0, &params);
        let b = render_note_raw(60, 80, 0.3, 0.2, 44100.0, &params);
        assert_eq!(a, b, "same params must render bit-identically");

        // Raw output must NOT be peak-normalized to 0.9.
        let peak = a.iter().map(|s| s.abs()).fold(0.0_f64, f64::max);
        assert!(peak > 0.0);
        assert!(
            (peak - 0.9).abs() > 1e-6,
            "raw render should not be normalized, peak = {peak}"
        );
    }

    #[test]
    fn render_note_raw_honours_param_overrides() {
        let base = params_for_note(60);
        let mut stiffer = base.clone();
        stiffer.hammer_params.stiffness *= 4.0;
        let a = render_note_raw(60, 80, 0.3, 0.2, 44100.0, &base);
        let b = render_note_raw(60, 80, 0.3, 0.2, 44100.0, &stiffer);
        assert_ne!(a, b, "param overrides must change the output");
    }

    #[test]
    fn test_render_c4() {
        let buffer = render_note(60, 80, 0.5, 0.5, 44100.0);
        assert_eq!(buffer.len(), 44100); // 0.5 + 0.5 seconds
        // Should have signal
        let peak = buffer.iter().map(|s| s.abs()).fold(0.0_f64, f64::max);
        assert!(peak > 0.1, "should have significant output, peak={peak}");
        assert!(peak <= 1.0, "should be normalized, peak={peak}");
    }

    #[test]
    fn test_render_a0_bass() {
        let buffer = render_note(21, 80, 1.0, 0.5, 44100.0);
        let peak = buffer.iter().map(|s| s.abs()).fold(0.0_f64, f64::max);
        assert!(peak > 0.01, "bass should produce output, peak={peak}");
    }

    #[test]
    fn test_render_c8_treble() {
        let buffer = render_note(108, 80, 0.3, 0.3, 44100.0);
        let peak = buffer.iter().map(|s| s.abs()).fold(0.0_f64, f64::max);
        assert!(peak > 0.01, "treble should produce output, peak={peak}");
    }

    #[test]
    fn test_velocity_affects_brightness() {
        // ff should have more high-frequency content than pp
        let pp = render_note(60, 20, 0.5, 0.0, 44100.0);
        let ff = render_note(60, 120, 0.5, 0.0, 44100.0);

        // Simple brightness proxy: ratio of sample differences (high-freq energy)
        let hf_energy =
            |buf: &[f64]| -> f64 { buf.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f64>() };

        let pp_hf = hf_energy(&pp);
        let ff_hf = hf_energy(&ff);
        // ff should have more high-frequency content
        assert!(
            ff_hf > pp_hf,
            "ff should be brighter: pp_hf={pp_hf:.4}, ff_hf={ff_hf:.4}"
        );
    }

    #[test]
    fn test_piano_model_multi_voice() {
        let mut piano = PianoModel::new(44100.0);
        piano.note_on(60, 80); // C4
        piano.note_on(64, 80); // E4
        piano.note_on(67, 80); // G4

        assert_eq!(piano.active_voices(), 3);

        let mut has_output = false;
        for _ in 0..4410 {
            let out = piano.process_one();
            if out.abs() > 1e-8 {
                has_output = true;
            }
        }
        assert!(has_output);
    }

    #[test]
    fn test_num_unison() {
        assert_eq!(num_unison_for_midi(21), 1); // A0 bass
        assert_eq!(num_unison_for_midi(36), 2); // C2 transition
        assert_eq!(num_unison_for_midi(60), 3); // C4 mid
        assert_eq!(num_unison_for_midi(96), 3); // C7 treble
    }

    #[test]
    fn test_has_damper() {
        assert!(has_damper(60)); // C4 has damper
        assert!(!has_damper(96)); // C7 no damper
        assert!(!has_damper(108)); // C8 no damper
    }

    #[test]
    fn test_sustain_pedal_holds_note() {
        let mut piano = PianoModel::new(44100.0);
        piano.set_sustain_pedal(true);
        piano.note_on(60, 80);

        // Note off with pedal down — voice should still be active
        piano.note_off(60);
        assert_eq!(piano.active_voices(), 1, "pedal should hold voice open");

        // Process briefly
        for _ in 0..100 {
            piano.process_one();
        }

        // Release pedal — damper should lower
        piano.set_sustain_pedal(false);
        assert_eq!(
            piano.voices.iter().filter(|v| v.sustained).count(),
            0,
            "all sustained flags cleared on pedal release"
        );
    }

    #[test]
    fn test_una_corda_reduces_unison() {
        let mut piano = PianoModel::new(44100.0);
        piano.set_una_corda(true);
        piano.note_on(60, 80); // C4 normally has 3 unison strings

        // With una corda, should have 2 unison strings
        let voice = piano.voices.last().unwrap();
        assert_eq!(
            voice.key.num_strings(),
            2,
            "una corda should reduce to 2 strings for C4"
        );
    }

    #[test]
    fn test_key_click_disabled() {
        let mut piano = PianoModel::new(44100.0);
        piano.set_key_click_enabled(false);
        // Should not panic
        piano.note_on(60, 80);
        for _ in 0..132 {
            piano.process_one();
        }
    }
}
