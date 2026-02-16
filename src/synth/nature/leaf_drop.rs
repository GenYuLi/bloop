use crate::dsp::envelope::ExpDecay;
use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::noise::NoiseGen;
use crate::dsp::oscillator::PhaseAccumulator;
use crate::synth::polyphonic::{PolyphonicInstrument, Voice};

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
pub struct LeafImpact {
    active: bool,
    time: f32,
    velocity: f32,
    sample_rate: f32,
    dt: f32,
    // Impact transient
    impact_decay: ExpDecay,
    noise: NoiseGen,
    // Leaf membrane modes (inharmonic thin plate)
    mode_phases: [PhaseAccumulator; 4],
    mode_freqs: [f32; 4],
    mode_decays: [ExpDecay; 4],
    // Leaf flutter (low-freq wobble after impact)
    flutter_phase: PhaseAccumulator,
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
            sample_rate,
            dt: 1.0 / sample_rate,
            impact_decay: ExpDecay::new(200.0, sample_rate),
            noise: NoiseGen::new(1),
            mode_phases: [PhaseAccumulator::new(sample_rate); 4],
            // Leaf membrane modes: inharmonic ratios typical of thin plates
            mode_freqs: [1200.0, 1850.0, 2700.0, 3900.0],
            mode_decays: std::array::from_fn(|i| {
                ExpDecay::new(30.0 + i as f32 * 15.0, sample_rate)
            }),
            flutter_phase: PhaseAccumulator::new(sample_rate),
            flutter_freq: 12.0, // ~12Hz leaf bounce
            flutter_decay: ExpDecay::new(5.0, sample_rate),
            filter: BiquadFilter::new(FilterType::BandPass, 2000.0, 0.8, sample_rate),
        }
    }

    fn trigger(&mut self, note: u8, velocity: f32) {
        self.active = true;
        self.time = 0.0;
        self.velocity = velocity;
        for pa in &mut self.mode_phases { pa.reset(); }
        self.flutter_phase.reset();

        let sr = self.sample_rate;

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

        self.impact_decay = ExpDecay::new(200.0, sr);
        self.impact_decay.trigger();
        for (i, decay) in self.mode_decays.iter_mut().enumerate() {
            *decay = ExpDecay::new(30.0 + i as f32 * 15.0, sr);
            decay.trigger();
        }
        self.flutter_decay = ExpDecay::new(5.0, sr);
        self.flutter_decay.trigger();

        self.filter = BiquadFilter::new(
            FilterType::BandPass,
            self.mode_freqs[0],
            0.8,
            sr,
        );
    }

    fn process_voice(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        let dt = self.dt;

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
            modal += self.mode_phases[i].tick(self.mode_freqs[i]) * gains[i] * env;
        }

        // 3. Leaf flutter: low-frequency wobble modulates amplitude
        let flutter_env = self.flutter_decay.next_sample();
        let flutter_mod = 1.0 + 0.3 * self.flutter_phase.tick(self.flutter_freq) * flutter_env;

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

impl Voice for LeafImpact {
    fn note_on(&mut self, note: u8, velocity: f32) {
        self.trigger(note, velocity);
    }

    fn note_off(&mut self) {
        // Impacts decay naturally
    }

    fn process(&mut self) -> f32 {
        self.process_voice()
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.dt = 1.0 / rate;
    }
}

/// Raindrop-on-leaf synthesizer.
///
/// Simulates raindrops hitting leaves of various sizes.
/// Use note pitch to control leaf size (low = big leaf, high = small leaf).
pub struct LeafDrop;

impl LeafDrop {
    pub fn new(sample_rate: f32) -> PolyphonicInstrument<LeafImpact> {
        let voices: Vec<LeafImpact> =
            (0..MAX_VOICES).map(|_| LeafImpact::new(sample_rate)).collect();
        PolyphonicInstrument::new(voices, 1.0, "Leaf Drop", sample_rate)
    }
}
