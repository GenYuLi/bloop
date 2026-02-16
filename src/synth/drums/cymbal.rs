use std::f32::consts::PI;

use crate::dsp::envelope::ExpDecay;
use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::noise::NoiseGen;

const NUM_MODES: usize = 6;

/// Cymbal synthesizer.
///
/// Inharmonic modal synthesis with per-mode decay rates.
/// Multiple non-integer-ratio partials create the metallic character.
/// Each mode decays independently — higher modes decay faster,
/// producing the natural "shimmer to dark" evolution of a real cymbal.
pub struct Cymbal {
    sample_rate: f32,
    active: bool,
    velocity: f32,
    // Phase accumulators for each mode
    phases: [f32; NUM_MODES],
    mode_decays: [ExpDecay; NUM_MODES],
    shimmer_decay: ExpDecay,
    noise: NoiseGen,
    hp_filter: BiquadFilter,
}

/// Mode frequencies (non-integer ratios of base frequency)
const MODE_RATIOS: [f32; NUM_MODES] = [1.0, 1.483, 2.806, 4.127, 5.654, 7.501];
const MODE_GAINS: [f32; NUM_MODES] = [1.0, 0.8, 0.5, 0.3, 0.2, 0.1];
/// Higher modes decay faster (realistic cymbal behavior)
const MODE_DECAY_RATES: [f32; NUM_MODES] = [1.5, 2.0, 3.0, 5.0, 8.0, 12.0];
const BASE_FREQ: f32 = 340.0;

impl Cymbal {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            active: false,
            velocity: 0.0,
            phases: [0.0; NUM_MODES],
            mode_decays: std::array::from_fn(|i| ExpDecay::new(MODE_DECAY_RATES[i], sample_rate)),
            shimmer_decay: ExpDecay::new(50.0, sample_rate),
            noise: NoiseGen::new(4),
            hp_filter: BiquadFilter::new(FilterType::HighPass, 4000.0, 0.707, sample_rate),
        }
    }

    pub fn trigger(&mut self, velocity: f32) {
        self.active = true;
        self.velocity = velocity;
        self.phases = [0.0; NUM_MODES];
        for (i, decay) in self.mode_decays.iter_mut().enumerate() {
            *decay = ExpDecay::new(MODE_DECAY_RATES[i], self.sample_rate);
            decay.trigger();
        }
        self.shimmer_decay = ExpDecay::new(50.0, self.sample_rate);
        self.shimmer_decay.trigger();
        self.hp_filter.reset();
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.hp_filter.set_params(4000.0, 0.707, rate);
    }

    pub fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        let dt = 1.0 / self.sample_rate;

        // Inharmonic modal synthesis with per-mode envelopes
        let mut modal_sum = 0.0;
        let mut any_mode_active = false;

        for i in 0..NUM_MODES {
            let env = self.mode_decays[i].next_sample();
            if self.mode_decays[i].is_active() {
                any_mode_active = true;
            }
            let freq = BASE_FREQ * MODE_RATIOS[i];
            self.phases[i] += 2.0 * PI * freq * dt;
            if self.phases[i] > 2.0 * PI {
                self.phases[i] -= 2.0 * PI;
            }
            modal_sum += self.phases[i].sin() * MODE_GAINS[i] * env;
        }
        modal_sum /= 3.0; // normalize

        // High-frequency shimmer (noise component)
        let shimmer_env = self.shimmer_decay.next_sample();
        let noise = self.noise.white();
        let shimmer = self.hp_filter.process(noise) * shimmer_env * 0.3;

        if !any_mode_active && !self.shimmer_decay.is_active() {
            self.active = false;
        }

        (modal_sum + shimmer) * self.velocity * 0.5
    }
}
