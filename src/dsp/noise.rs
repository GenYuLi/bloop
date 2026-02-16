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
