use std::f32::consts::PI;

use crate::dsp::filter::{BiquadFilter, FilterType};

/// Simple pseudo-random noise generator using a linear congruential generator.
/// Deterministic when seeded.
#[derive(Debug, Clone)]
pub struct NoiseGen {
    state: u32,
}

impl NoiseGen {
    pub fn new(seed: u32) -> Self {
        Self {
            state: seed.max(1),
        }
    }

    /// Generate the next random u32.
    fn next_u32(&mut self) -> u32 {
        // LCG parameters from Numerical Recipes
        self.state = self.state.wrapping_mul(1664525).wrapping_add(1013904223);
        self.state
    }

    /// White noise: uniform distribution in -1.0..1.0
    #[inline]
    pub fn white(&mut self) -> f32 {
        let val = self.next_u32();
        (val as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Pink noise generator using the Voss-McCartney algorithm.
/// Produces noise with approximately -3dB/octave rolloff.
#[derive(Debug, Clone)]
pub struct PinkNoise {
    rng: NoiseGen,
    rows: [f32; 16],
    running_sum: f32,
    index: u32,
}

impl PinkNoise {
    pub fn new(seed: u32) -> Self {
        let mut rng = NoiseGen::new(seed);
        let mut rows = [0.0f32; 16];
        let mut running_sum = 0.0;
        for row in &mut rows {
            *row = rng.white();
            running_sum += *row;
        }
        Self {
            rng,
            rows,
            running_sum,
            index: 0,
        }
    }

    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        self.index = self.index.wrapping_add(1);
        let last_index = self.index.wrapping_sub(1);
        let changed = self.index ^ last_index;

        for i in 0..16u32 {
            if changed & (1 << i) != 0 {
                self.running_sum -= self.rows[i as usize];
                self.rows[i as usize] = self.rng.white();
                self.running_sum += self.rows[i as usize];
                break;
            }
        }

        (self.running_sum / 16.0 + self.rng.white()) / 2.0
    }
}

/// Brownian (red) noise generator — integrated white noise.
/// Produces noise with approximately −6dB/octave rolloff.
/// Good for low-frequency rumble and subtle movement.
#[derive(Debug, Clone)]
pub struct BrownNoise {
    rng: NoiseGen,
    state: f32,
}

impl BrownNoise {
    pub fn new(seed: u32) -> Self {
        Self {
            rng: NoiseGen::new(seed),
            state: 0.0,
        }
    }

    pub fn next_sample(&mut self) -> f32 {
        self.state += self.rng.white() * 0.02;
        self.state *= 0.999; // leaky integrator prevents DC drift
        self.state
    }
}

/// Velvet noise generator — sparse random impulse train.
///
/// Produces random +/-1 impulses at a specified density (impulses/sec).
/// Perceptually similar to white noise but with far fewer non-zero samples.
/// Useful for efficient reverb and string excitation (Valimaki 2004).
#[derive(Debug, Clone)]
pub struct VelvetNoise {
    rng: NoiseGen,
    density: f32,
    counter: f32,
    sample_rate: f32,
}

impl VelvetNoise {
    pub fn new(density: f32, sample_rate: f32, seed: u32) -> Self {
        Self {
            rng: NoiseGen::new(seed),
            density,
            counter: 0.0,
            sample_rate,
        }
    }

    pub fn next_sample(&mut self) -> f32 {
        self.counter += self.density / self.sample_rate;
        if self.counter >= 1.0 {
            self.counter -= 1.0;
            if self.rng.white() > 0.0 { 1.0 } else { -1.0 }
        } else {
            0.0
        }
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
    }
}

/// Noise color selection for NoiseExciter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NoiseColor {
    White,
    Pink,
    Brown,
    Velvet,
}

/// Window function for noise bursts.
#[derive(Debug, Clone, Copy)]
pub enum Window {
    /// Hann window: smooth fade in/out.
    Hann,
    /// Tukey window: flat middle with cosine tapers. Alpha controls taper fraction.
    Tukey(f32),
}

impl Window {
    /// Compute window value at position `n` out of `total` samples.
    pub fn value(&self, n: usize, total: usize) -> f32 {
        if total <= 1 {
            return 1.0;
        }
        let t = n as f32 / (total - 1) as f32;
        match self {
            Window::Hann => 0.5 * (1.0 - (2.0 * PI * t).cos()),
            Window::Tukey(alpha) => {
                let a = alpha.clamp(0.0, 1.0);
                if a == 0.0 {
                    return 1.0;
                }
                if t < a / 2.0 {
                    0.5 * (1.0 - (2.0 * PI * t / a).cos())
                } else if t > 1.0 - a / 2.0 {
                    0.5 * (1.0 - (2.0 * PI * (1.0 - t) / a).cos())
                } else {
                    1.0
                }
            }
        }
    }
}

/// Unified noise excitation system.
///
/// Replaces ad-hoc noise generation across instruments with a configurable
/// noise source + filter bank. Supports continuous (per-sample) and burst modes.
pub struct NoiseExciter {
    white: NoiseGen,
    pink: Option<PinkNoise>,
    brown: Option<BrownNoise>,
    velvet: Option<VelvetNoise>,
    color: NoiseColor,
    filters: Vec<BiquadFilter>,
    sample_rate: f32,
}

impl NoiseExciter {
    pub fn new(color: NoiseColor, sample_rate: f32) -> Self {
        let mut exciter = Self {
            white: NoiseGen::new(42),
            pink: None,
            brown: None,
            velvet: None,
            color,
            filters: Vec::new(),
            sample_rate,
        };
        match color {
            NoiseColor::White => {}
            NoiseColor::Pink => {
                exciter.pink = Some(PinkNoise::new(42));
            }
            NoiseColor::Brown => {
                exciter.brown = Some(BrownNoise::new(42));
            }
            NoiseColor::Velvet => {
                exciter.velvet = Some(VelvetNoise::new(8000.0, sample_rate, 42));
            }
        }
        exciter
    }

    /// Add a filter to the chain (builder pattern).
    pub fn with_filter(mut self, filter: BiquadFilter) -> Self {
        self.filters.push(filter);
        self
    }

    /// Set the seed for reproducible noise.
    pub fn with_seed(mut self, seed: u32) -> Self {
        self.white = NoiseGen::new(seed);
        match self.color {
            NoiseColor::Pink => {
                self.pink = Some(PinkNoise::new(seed));
            }
            NoiseColor::Brown => {
                self.brown = Some(BrownNoise::new(seed));
            }
            NoiseColor::Velvet => {
                self.velvet = Some(VelvetNoise::new(8000.0, self.sample_rate, seed));
            }
            _ => {}
        }
        self
    }

    /// Generate one sample of raw (unfiltered) noise.
    fn raw_sample(&mut self) -> f32 {
        match self.color {
            NoiseColor::White => self.white.white(),
            NoiseColor::Pink => self.pink.as_mut().unwrap().next_sample(),
            NoiseColor::Brown => self.brown.as_mut().unwrap().next_sample(),
            NoiseColor::Velvet => self.velvet.as_mut().unwrap().next_sample(),
        }
    }

    /// Generate one sample of filtered noise.
    pub fn next_sample(&mut self) -> f32 {
        let mut sample = self.raw_sample();
        for filter in &mut self.filters {
            sample = filter.process(sample);
        }
        sample
    }

    /// Fill a buffer with a windowed noise burst.
    pub fn fill_burst(&mut self, buf: &mut [f32], velocity: f32, window: Window) {
        let len = buf.len();
        for (i, sample) in buf.iter_mut().enumerate() {
            let w = window.value(i, len);
            *sample = self.next_sample() * velocity * w;
        }
    }

    /// Fill a buffer with filtered noise (continuous mode, no windowing).
    pub fn fill_block(&mut self, buf: &mut [f32]) {
        for sample in buf.iter_mut() {
            *sample = self.next_sample();
        }
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        if let Some(ref mut v) = self.velvet {
            v.set_sample_rate(rate);
        }
    }

    // --- Presets ---

    /// Guitar pluck excitation: white noise burst.
    pub fn guitar_pluck(sample_rate: f32) -> Self {
        Self::new(NoiseColor::White, sample_rate)
    }

    /// Piano hammer excitation: white noise with low-pass shaping.
    pub fn piano_hammer(cutoff: f32, sample_rate: f32) -> Self {
        Self::new(NoiseColor::White, sample_rate)
            .with_filter(BiquadFilter::new(FilterType::LowPass, cutoff, 0.707, sample_rate))
    }

    /// Snare wire: white noise -> BP 3.5kHz -> HP 1.5kHz.
    pub fn snare_wire(sample_rate: f32) -> Self {
        Self::new(NoiseColor::White, sample_rate)
            .with_filter(BiquadFilter::new(FilterType::BandPass, 3500.0, 1.2, sample_rate))
            .with_filter(BiquadFilter::new(FilterType::HighPass, 1500.0, 0.707, sample_rate))
    }

    /// Hi-hat wash: white noise -> BP 8kHz -> HP 6kHz.
    pub fn hihat_wash(sample_rate: f32) -> Self {
        Self::new(NoiseColor::White, sample_rate)
            .with_filter(BiquadFilter::new(FilterType::BandPass, 8000.0, 1.5, sample_rate))
            .with_filter(BiquadFilter::new(FilterType::HighPass, 6000.0, 0.707, sample_rate))
    }

    /// Rain ambient wash: pink noise.
    pub fn rain_wash(sample_rate: f32) -> Self {
        Self::new(NoiseColor::Pink, sample_rate)
    }

    /// Wind source: pink noise.
    pub fn wind_source(sample_rate: f32) -> Self {
        Self::new(NoiseColor::Pink, sample_rate)
    }
}
