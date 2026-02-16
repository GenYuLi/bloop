use std::f32::consts::PI;

use crate::dsp::envelope::ExpDecay;
use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::noise::NoiseGen;
use crate::synth::instrument::Instrument;

/// Maximum simultaneous impacts
const MAX_VOICES: usize = 8;

/// Raindrop hitting a leaf — physical modeling.
///
/// The physics:
/// 1. **Impact transient**: Very short broadband burst (raindrop splat)
/// 2. **Leaf membrane vibration**: Thin plate modal synthesis
///    - Leaves are irregular thin membranes → inharmonic modes
///    - Heavily damped (soft tissue absorbs energy fast)
///    - Higher modes than a water surface (stiffer than water)
/// 3. **Leaf flutter**: The impact makes the leaf bounce/vibrate
///    low-frequency flutter modulates the decay
///
/// Different from water-surface drops:
/// - More "pat/tap" than "plop/bloop"
/// - Higher frequency, shorter decay
/// - Leaf bounce adds a secondary wobble
struct LeafImpact {
    active: bool,
    time: f32,
    velocity: f32,
    // Impact transient
    impact_decay: ExpDecay,
    noise: NoiseGen,
    // Leaf membrane modes (inharmonic thin plate)
    mode_phases: [f32; 4],
    mode_freqs: [f32; 4],
    mode_decays: [ExpDecay; 4],
    // Leaf flutter (low-freq wobble after impact)
    flutter_phase: f32,
    flutter_freq: f32,
    flutter_decay: ExpDecay,
    // Output filter
    filter: BiquadFilter,
}

impl LeafImpact {
    fn new(sample_rate: f32) -> Self {
        Self {
            active: false,
            time: 0.0,
            velocity: 0.0,
            impact_decay: ExpDecay::new(200.0, sample_rate),
            noise: NoiseGen::new(1),
            mode_phases: [0.0; 4],
            // Leaf membrane modes: inharmonic ratios typical of thin plates
            mode_freqs: [1200.0, 1850.0, 2700.0, 3900.0],
            mode_decays: std::array::from_fn(|i| {
                ExpDecay::new(30.0 + i as f32 * 15.0, sample_rate)
            }),
            flutter_phase: 0.0,
            flutter_freq: 12.0, // ~12Hz leaf bounce
            flutter_decay: ExpDecay::new(5.0, sample_rate),
            filter: BiquadFilter::new(FilterType::BandPass, 2000.0, 0.8, sample_rate),
        }
    }

    fn trigger(&mut self, velocity: f32, note: u8, sample_rate: f32) {
        self.active = true;
        self.time = 0.0;
        self.velocity = velocity;
        self.mode_phases = [0.0; 4];
        self.flutter_phase = 0.0;

        // Vary leaf properties based on note:
        // lower note = larger leaf (lower modes), higher = smaller leaf
        let size_factor = 0.5 + 1.5 * (1.0 - note as f32 / 127.0);
        self.mode_freqs = [
            1200.0 / size_factor,
            1850.0 / size_factor,
            2700.0 / size_factor,
            3900.0 / size_factor,
        ];
        self.flutter_freq = 8.0 + 8.0 * (note as f32 / 127.0); // Smaller leaf = faster flutter

        self.impact_decay = ExpDecay::new(200.0, sample_rate);
        self.impact_decay.trigger();
        for (i, decay) in self.mode_decays.iter_mut().enumerate() {
            *decay = ExpDecay::new(30.0 + i as f32 * 15.0, sample_rate);
            decay.trigger();
        }
        self.flutter_decay = ExpDecay::new(5.0, sample_rate);
        self.flutter_decay.trigger();

        self.filter = BiquadFilter::new(
            FilterType::BandPass,
            self.mode_freqs[0],
            0.8,
            sample_rate,
        );
    }

    fn process(&mut self, sample_rate: f32) -> f32 {
        if !self.active {
            return 0.0;
        }

        let dt = 1.0 / sample_rate;

        // 1. Impact transient: short noise burst (the "pat")
        let impact_env = self.impact_decay.next_sample();
        let impact = self.noise.white() * impact_env * 0.5;

        // 2. Leaf membrane modes
        let mut modal = 0.0;
        let mut any_active = false;
        let gains = [0.5, 0.3, 0.15, 0.08];

        for i in 0..4 {
            let env = self.mode_decays[i].next_sample();
            if self.mode_decays[i].is_active() {
                any_active = true;
            }
            self.mode_phases[i] += 2.0 * PI * self.mode_freqs[i] * dt;
            if self.mode_phases[i] > 2.0 * PI {
                self.mode_phases[i] -= 2.0 * PI;
            }
            modal += self.mode_phases[i].sin() * gains[i] * env;
        }

        // 3. Leaf flutter: low-frequency wobble modulates amplitude
        self.flutter_phase += 2.0 * PI * self.flutter_freq * dt;
        if self.flutter_phase > 2.0 * PI {
            self.flutter_phase -= 2.0 * PI;
        }
        let flutter_env = self.flutter_decay.next_sample();
        let flutter_mod = 1.0 + 0.3 * self.flutter_phase.sin() * flutter_env;

        // Combine
        let raw = (impact + modal * 0.5) * flutter_mod * self.velocity;
        let filtered = self.filter.process(raw);

        self.time += dt;

        if !any_active && !self.impact_decay.is_active() {
            self.active = false;
        }

        filtered
    }
}

/// Raindrop-on-leaf synthesizer.
///
/// Simulates raindrops hitting leaves of various sizes.
/// Use note pitch to control leaf size (low = big leaf, high = small leaf).
pub struct LeafDrop {
    sample_rate: f32,
    voices: Vec<LeafImpact>,
}

impl LeafDrop {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            voices: (0..MAX_VOICES).map(|_| LeafImpact::new(sample_rate)).collect(),
        }
    }

    fn find_free_voice(&self) -> usize {
        if let Some(idx) = self.voices.iter().position(|v| !v.active) {
            return idx;
        }
        0 // steal first voice
    }
}

impl Instrument for LeafDrop {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let idx = self.find_free_voice();
        let sr = self.sample_rate;
        self.voices[idx].trigger(velocity, note, sr);
    }

    fn note_off(&mut self, _note: u8) {
        // Impacts decay naturally
    }

    fn process(&mut self) -> f32 {
        let sr = self.sample_rate;
        let mut out = 0.0;
        for voice in &mut self.voices {
            out += voice.process(sr);
        }
        out.clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        "Leaf Drop"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
    }
}
