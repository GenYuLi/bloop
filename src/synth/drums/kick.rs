use std::f32::consts::PI;

use crate::dsp::envelope::ExpDecay;
use crate::dsp::noise::NoiseGen;

/// Kick drum synthesizer.
///
/// Uses a sine wave with a pitch envelope (150Hz -> 50Hz sweep)
/// plus a short noise burst for the transient "click".
/// Includes tanh saturation for warmth and a sub-harmonic for weight.
pub struct Kick {
    sample_rate: f32,
    active: bool,
    phase: f32,
    sub_phase: f32,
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
            active: false,
            phase: 0.0,
            sub_phase: 0.0,
            time: 0.0,
            velocity: 0.0,
            body_decay: ExpDecay::new(8.0, sample_rate),
            click_decay: ExpDecay::new(80.0, sample_rate),
            noise: NoiseGen::new(1),
        }
    }

    pub fn trigger(&mut self, velocity: f32) {
        self.active = true;
        self.phase = 0.0;
        self.sub_phase = 0.0;
        self.time = 0.0;
        self.velocity = velocity;
        self.body_decay = ExpDecay::new(8.0, self.sample_rate);
        self.body_decay.trigger();
        self.click_decay = ExpDecay::new(80.0, self.sample_rate);
        self.click_decay.trigger();
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
    }

    pub fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        let dt = 1.0 / self.sample_rate;

        // Pitch envelope: exponential sweep from 150Hz to 50Hz
        let pitch = 50.0 + 100.0 * (-30.0 * self.time).exp();

        // Phase accumulation (eliminates glitches from changing frequency)
        self.phase += 2.0 * PI * pitch * dt;
        if self.phase > 2.0 * PI {
            self.phase -= 2.0 * PI;
        }

        // Sub-harmonic (one octave below, adds weight)
        self.sub_phase += 2.0 * PI * (pitch * 0.5) * dt;
        if self.sub_phase > 2.0 * PI {
            self.sub_phase -= 2.0 * PI;
        }

        // Body: sine wave at swept pitch
        let body_env = self.body_decay.next_sample();
        let body = self.phase.sin() * body_env;
        let sub = self.sub_phase.sin() * body_env * 0.4;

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
