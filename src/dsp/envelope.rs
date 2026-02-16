/// ADSR envelope generator.
///
/// Stages: Attack → Decay → Sustain (held) → Release
/// All times are in seconds.
#[derive(Debug, Clone)]
pub struct Adsr {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32, // sustain level (0.0..1.0)
    pub release: f32,
    state: AdsrState,
    level: f32,
    time_in_stage: f32,
    sample_rate: f32,
    dt: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum AdsrState {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

impl Adsr {
    pub fn new(attack: f32, decay: f32, sustain: f32, release: f32, sample_rate: f32) -> Self {
        Self {
            attack,
            decay,
            sustain: sustain.clamp(0.0, 1.0),
            release,
            state: AdsrState::Idle,
            level: 0.0,
            time_in_stage: 0.0,
            sample_rate,
            dt: 1.0 / sample_rate,
        }
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.dt = 1.0 / rate;
    }

    pub fn trigger(&mut self) {
        self.state = AdsrState::Attack;
        self.time_in_stage = 0.0;
    }

    pub fn release(&mut self) {
        if self.state != AdsrState::Idle {
            self.state = AdsrState::Release;
            self.time_in_stage = 0.0;
        }
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.state != AdsrState::Idle
    }

    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        let dt = self.dt;

        match self.state {
            AdsrState::Idle => {
                self.level = 0.0;
            }
            AdsrState::Attack => {
                if self.attack > 0.0 {
                    self.level = (self.time_in_stage / self.attack).min(1.0);
                } else {
                    self.level = 1.0;
                }
                self.time_in_stage += dt;
                if self.time_in_stage >= self.attack {
                    self.state = AdsrState::Decay;
                    self.time_in_stage = 0.0;
                    self.level = 1.0;
                }
            }
            AdsrState::Decay => {
                if self.decay > 0.0 {
                    let t = (self.time_in_stage / self.decay).min(1.0);
                    self.level = 1.0 + (self.sustain - 1.0) * t;
                } else {
                    self.level = self.sustain;
                }
                self.time_in_stage += dt;
                if self.time_in_stage >= self.decay {
                    self.state = AdsrState::Sustain;
                    self.level = self.sustain;
                }
            }
            AdsrState::Sustain => {
                self.level = self.sustain;
            }
            AdsrState::Release => {
                if self.release > 0.0 {
                    let t = (self.time_in_stage / self.release).min(1.0);
                    // Exponential-ish release from current level
                    self.level = self.sustain * (1.0 - t);
                } else {
                    self.level = 0.0;
                }
                self.time_in_stage += dt;
                if self.time_in_stage >= self.release {
                    self.state = AdsrState::Idle;
                    self.level = 0.0;
                }
            }
        }

        self.level
    }
}

/// Simple exponential decay envelope.
/// Useful for percussion and plucked strings.
#[derive(Debug, Clone)]
pub struct ExpDecay {
    pub decay_rate: f32, // Higher = faster decay
    time: f32,
    dt: f32,
    sample_rate: f32,
    active: bool,
}

impl ExpDecay {
    pub fn new(decay_rate: f32, sample_rate: f32) -> Self {
        Self {
            decay_rate,
            time: 0.0,
            dt: 1.0 / sample_rate,
            sample_rate,
            active: false,
        }
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.dt = 1.0 / rate;
    }

    pub fn trigger(&mut self) {
        self.active = true;
        self.time = 0.0;
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.active
    }

    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let level = (-self.decay_rate * self.time).exp();
        self.time += self.dt;
        if level < 0.0001 {
            self.active = false;
            return 0.0;
        }
        level
    }
}
