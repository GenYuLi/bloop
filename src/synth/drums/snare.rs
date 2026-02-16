use crate::dsp::envelope::ExpDecay;
use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::noise::NoiseGen;
use crate::dsp::oscillator::PhaseAccumulator;

/// Snare drum synthesizer.
///
/// Combines:
/// 1. Modal body resonance (three modes at ~180Hz, ~330Hz, ~500Hz) with pitch envelope
/// 2. Filtered noise band (snare wire buzz) through band-pass filter
pub struct Snare {
    sample_rate: f32,
    dt: f32,
    active: bool,
    time: f32,
    velocity: f32,
    // Phase accumulators for each body mode
    phase1: PhaseAccumulator,
    phase2: PhaseAccumulator,
    phase3: PhaseAccumulator,
    body_decay: ExpDecay,
    noise_decay: ExpDecay,
    noise: NoiseGen,
    noise_bp_filter: BiquadFilter,
    noise_hp_filter: BiquadFilter,
}

impl Snare {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            dt: 1.0 / sample_rate,
            active: false,
            time: 0.0,
            velocity: 0.0,
            phase1: PhaseAccumulator::new(sample_rate),
            phase2: PhaseAccumulator::new(sample_rate),
            phase3: PhaseAccumulator::new(sample_rate),
            body_decay: ExpDecay::new(20.0, sample_rate),
            noise_decay: ExpDecay::new(12.0, sample_rate),
            noise: NoiseGen::new(2),
            // Snare wire: band-pass around 2-5kHz for that crisp sizzle
            noise_bp_filter: BiquadFilter::new(FilterType::BandPass, 3500.0, 1.2, sample_rate),
            noise_hp_filter: BiquadFilter::new(FilterType::HighPass, 1500.0, 0.707, sample_rate),
        }
    }

    pub fn trigger(&mut self, velocity: f32) {
        self.active = true;
        self.time = 0.0;
        self.velocity = velocity;
        self.phase1.reset();
        self.phase2.reset();
        self.phase3.reset();
        self.body_decay = ExpDecay::new(20.0, self.sample_rate);
        self.body_decay.trigger();
        self.noise_decay = ExpDecay::new(12.0, self.sample_rate);
        self.noise_decay.trigger();
        self.noise_bp_filter.reset();
        self.noise_hp_filter.reset();
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.dt = 1.0 / rate;
        self.noise_bp_filter.set_params(3500.0, 1.2, rate);
        self.noise_hp_filter.set_params(1500.0, 0.707, rate);
    }

    pub fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        let dt = self.dt;

        // Slight pitch envelope on body modes (drops ~20% in first 10ms)
        let pitch_env = 1.0 + 0.2 * (-100.0 * self.time).exp();

        // Body: three resonant modes
        let body_env = self.body_decay.next_sample();
        let mode1 = self.phase1.tick(180.0 * pitch_env) * 0.55;
        let mode2 = self.phase2.tick(330.0 * pitch_env) * 0.3;
        let mode3 = self.phase3.tick(500.0 * pitch_env) * 0.15;
        let body = (mode1 + mode2 + mode3) * body_env;

        // Snare wire noise: band-pass filtered for realistic sizzle
        let noise_env = self.noise_decay.next_sample();
        let raw_noise = self.noise.white();
        let filtered = self.noise_bp_filter.process(raw_noise);
        let filtered = self.noise_hp_filter.process(filtered);
        let snare_wire = filtered * noise_env * 0.7;

        self.time += dt;

        if !self.body_decay.is_active() && !self.noise_decay.is_active() {
            self.active = false;
        }

        (body + snare_wire) * self.velocity
    }
}
