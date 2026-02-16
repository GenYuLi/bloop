use crate::dsp::envelope::ExpDecay;
use crate::dsp::noise::NoiseGen;
use crate::dsp::oscillator::PhaseAccumulator;

/// Kick drum synthesizer.
///
/// Uses a sine wave with a pitch envelope (150Hz -> 50Hz sweep)
/// plus a short noise burst for the transient "click".
/// Includes tanh saturation for warmth and a sub-harmonic for weight.
pub struct Kick {
    sample_rate: f32,
    dt: f32,
    active: bool,
    phase: PhaseAccumulator,
    sub_phase: PhaseAccumulator,
    time: f32,
    velocity: f32,
    body_decay: ExpDecay,
    click_decay: ExpDecay,
    noise: NoiseGen,
}

impl Kick {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            dt: 1.0 / sample_rate,
            active: false,
            phase: PhaseAccumulator::new(sample_rate),
            sub_phase: PhaseAccumulator::new(sample_rate),
            time: 0.0,
            velocity: 0.0,
            body_decay: ExpDecay::new(8.0, sample_rate),
            click_decay: ExpDecay::new(80.0, sample_rate),
            noise: NoiseGen::new(1),
        }
    }

    pub fn trigger(&mut self, velocity: f32) {
        self.active = true;
        self.phase.reset();
        self.sub_phase.reset();
        self.time = 0.0;
        self.velocity = velocity;
        self.body_decay = ExpDecay::new(8.0, self.sample_rate);
        self.body_decay.trigger();
        self.click_decay = ExpDecay::new(80.0, self.sample_rate);
        self.click_decay.trigger();
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.dt = 1.0 / rate;
    }

    pub fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        let dt = self.dt;

        // Pitch envelope: exponential sweep from 150Hz to 50Hz
        let pitch = 50.0 + 100.0 * (-30.0 * self.time).exp();

        // Body: sine wave at swept pitch + sub-harmonic (one octave below)
        let body_env = self.body_decay.next_sample();
        let body = self.phase.tick(pitch) * body_env;
        let sub = self.sub_phase.tick(pitch * 0.5) * body_env * 0.4;

        // Click: short noise burst
        let click_env = self.click_decay.next_sample();
        let click = self.noise.white() * click_env * 0.5;

        self.time += dt;

        if !self.body_decay.is_active() && !self.click_decay.is_active() {
            self.active = false;
        }

        // Soft saturation (tanh waveshaping) for warmth and punch
        let raw = (body + sub + click) * self.velocity;
        (raw * 1.5).tanh()
    }
}
