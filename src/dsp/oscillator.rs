use std::f32::consts::PI;

/// Waveform types for the oscillator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Waveform {
    Sine,
    Saw,
    Square,
    Triangle,
}

/// A band-limited oscillator that generates audio samples at a given frequency.
#[derive(Debug, Clone)]
pub struct Oscillator {
    pub waveform: Waveform,
    pub frequency: f32,
    phase: f32,
    sample_rate: f32,
}

impl Oscillator {
    pub fn new(waveform: Waveform, frequency: f32, sample_rate: f32) -> Self {
        Self {
            waveform,
            frequency,
            phase: 0.0,
            sample_rate,
        }
    }

    pub fn set_frequency(&mut self, freq: f32) {
        self.frequency = freq;
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Generate the next sample and advance phase.
    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        let value = match self.waveform {
            Waveform::Sine => (2.0 * PI * self.phase).sin(),
            Waveform::Saw => 2.0 * (self.phase - (self.phase + 0.5).floor()),
            Waveform::Square => {
                if self.phase.fract() < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Waveform::Triangle => {
                let p = self.phase.fract();
                if p < 0.25 {
                    4.0 * p
                } else if p < 0.75 {
                    2.0 - 4.0 * p
                } else {
                    -4.0 + 4.0 * p
                }
            }
        };

        self.phase += self.frequency / self.sample_rate;
        // Keep phase in a reasonable range to avoid floating-point precision loss
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        }

        value
    }
}

/// Reusable phase accumulator for sinusoidal oscillators.
///
/// Replaces the common pattern of manual phase tracking:
/// ```text
/// phase += 2π * freq * dt;
/// if phase > 2π { phase -= 2π; }
/// output = phase.sin();
/// ```
///
/// Used across drum synths, nature sounds, and water drops.
#[derive(Debug, Clone, Copy)]
pub struct PhaseAccumulator {
    phase: f32,
    sample_rate: f32,
    two_pi_over_sr: f32,
}

impl PhaseAccumulator {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            phase: 0.0,
            sample_rate,
            two_pi_over_sr: 2.0 * PI / sample_rate,
        }
    }

    /// Reset phase to zero.
    #[inline]
    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Advance phase by one sample at `freq` Hz and return sin(phase).
    #[inline]
    pub fn tick(&mut self, freq: f32) -> f32 {
        self.phase += freq * self.two_pi_over_sr;
        if self.phase > 2.0 * PI {
            self.phase -= 2.0 * PI;
        }
        self.phase.sin()
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.two_pi_over_sr = 2.0 * PI / rate;
    }
}
