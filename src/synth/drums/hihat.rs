use std::f32::consts::PI;

use crate::dsp::envelope::ExpDecay;
use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::noise::NoiseGen;

/// Number of inharmonic metallic partials for the hi-hat.
const NUM_METALLIC_MODES: usize = 6;

/// Hi-hat synthesizer.
///
/// Combines:
/// 1. Inharmonic square-wave oscillators for metallic character
/// 2. Band-pass filtered noise for the "washy" component
/// Supports closed (short) and open (long) modes.
pub struct HiHat {
    sample_rate: f32,
    active: bool,
    velocity: f32,
    decay: ExpDecay,
    noise: NoiseGen,
    bp_filter: BiquadFilter,
    hp_filter: BiquadFilter,
    // Metallic component: inharmonic oscillator phases
    metal_phases: [f32; NUM_METALLIC_MODES],
    metal_decay: ExpDecay,
}

/// Non-integer frequency ratios that produce the distinctive
/// metallic hi-hat sound (based on measurements of real cymbals).
const METAL_RATIOS: [f32; NUM_METALLIC_MODES] = [1.0, 1.342, 1.616, 1.997, 2.320, 2.715];
const METAL_BASE_FREQ: f32 = 1047.0; // ~C6
const METAL_GAINS: [f32; NUM_METALLIC_MODES] = [1.0, 0.8, 0.6, 0.45, 0.3, 0.2];

impl HiHat {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            active: false,
            velocity: 0.0,
            decay: ExpDecay::new(60.0, sample_rate),
            noise: NoiseGen::new(3),
            bp_filter: BiquadFilter::new(FilterType::BandPass, 8000.0, 1.5, sample_rate),
            hp_filter: BiquadFilter::new(FilterType::HighPass, 6000.0, 0.707, sample_rate),
            metal_phases: [0.0; NUM_METALLIC_MODES],
            metal_decay: ExpDecay::new(60.0, sample_rate),
        }
    }

    pub fn trigger(&mut self, velocity: f32, open: bool) {
        self.active = true;
        self.velocity = velocity;
        self.metal_phases = [0.0; NUM_METALLIC_MODES];
        // Closed hi-hat decays fast, open decays slowly
        let decay_rate = if open { 8.0 } else { 60.0 };
        let metal_decay_rate = if open { 6.0 } else { 50.0 };
        self.decay = ExpDecay::new(decay_rate, self.sample_rate);
        self.decay.trigger();
        self.metal_decay = ExpDecay::new(metal_decay_rate, self.sample_rate);
        self.metal_decay.trigger();
        self.bp_filter.reset();
        self.hp_filter.reset();
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.bp_filter.set_params(8000.0, 1.5, rate);
        self.hp_filter.set_params(6000.0, 0.707, rate);
    }

    pub fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        let dt = 1.0 / self.sample_rate;

        // Metallic component: sum of inharmonic square-wave-like oscillators
        let metal_env = self.metal_decay.next_sample();
        let mut metallic = 0.0;
        for i in 0..NUM_METALLIC_MODES {
            let freq = METAL_BASE_FREQ * METAL_RATIOS[i];
            self.metal_phases[i] += 2.0 * PI * freq * dt;
            if self.metal_phases[i] > 2.0 * PI {
                self.metal_phases[i] -= 2.0 * PI;
            }
            // Use a squared sine for a more metallic, clangorous timbre
            let osc = self.metal_phases[i].sin();
            metallic += osc * osc.signum() * METAL_GAINS[i];
        }
        metallic *= metal_env * 0.2;

        // Noise component: filtered for the "washy" character
        let noise_env = self.decay.next_sample();
        let noise = self.noise.white();
        let filtered = self.bp_filter.process(noise);
        let filtered = self.hp_filter.process(filtered);
        let noise_out = filtered * noise_env * 0.4;

        if !self.decay.is_active() && !self.metal_decay.is_active() {
            self.active = false;
        }

        (metallic + noise_out) * self.velocity
    }
}
