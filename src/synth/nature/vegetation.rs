use std::f32::consts::PI;

use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::noise::{NoiseGen, PinkNoise};
use crate::synth::instrument::Instrument;

/// Type of vegetation, which determines the acoustic character of wind interaction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VegetationType {
    /// Grass: high-frequency rustling, thin and sharp
    /// Physics: many tiny blades vibrate at high frequency, creating a shimmering hiss
    Grass,

    /// Leaves (small tree / bush): mid-frequency fluttering, intermittent
    /// Physics: flat surfaces flutter in wind, creating random amplitude-modulated noise
    Leaves,

    /// Large tree (oak/pine): low-frequency whooshing, deep and resonant
    /// Physics: large canopy acts as a low-pass filter on wind, trunk resonance adds bass
    BigTree,

    /// Banyan tree (榕樹): complex layered sound
    /// Physics: dense canopy of small leaves + hanging aerial roots create
    /// whistling/singing at certain wind speeds + rich rustling
    Banyan,
}

/// Wind-through-vegetation synthesizer.
///
/// Physically models how wind interacts with different plant structures:
/// - Each type has a characteristic frequency range and modulation pattern
/// - Intensity controls wind speed (affects volume and spectral brightness)
/// - Random flutter events simulate individual leaves/branches catching gusts
pub struct Vegetation {
    sample_rate: f32,
    veg_type: VegetationType,
    intensity: f32,

    // Noise sources
    pink: PinkNoise,
    white_rng: NoiseGen,

    // Main spectral shaping
    filter_lo: BiquadFilter,
    filter_mid: BiquadFilter,
    filter_hi: BiquadFilter,

    // Flutter modulation (random leaf/branch catches)
    flutter_rng: NoiseGen,
    flutter_phase: f32,
    flutter_target: f32,
    flutter_current: f32,

    // For Banyan: aerial root whistling
    whistle_phases: [f32; 3],
    whistle_freqs: [f32; 3],

    // Gust envelope
    gust_phase: f32,
    gust_speed: f32,
}

impl Vegetation {
    pub fn new(veg_type: VegetationType, sample_rate: f32) -> Self {
        let (lo_freq, lo_q, mid_freq, mid_q, hi_freq, hi_q) = match veg_type {
            VegetationType::Grass => (2000.0, 0.5, 5000.0, 1.0, 8000.0, 0.7),
            VegetationType::Leaves => (500.0, 0.4, 2000.0, 0.8, 5000.0, 0.5),
            VegetationType::BigTree => (100.0, 0.3, 300.0, 0.5, 1000.0, 0.4),
            VegetationType::Banyan => (200.0, 0.4, 1000.0, 0.7, 4000.0, 0.6),
        };

        Self {
            sample_rate,
            veg_type,
            intensity: 0.0,
            pink: PinkNoise::new(200),
            white_rng: NoiseGen::new(201),
            filter_lo: BiquadFilter::new(FilterType::BandPass, lo_freq, lo_q, sample_rate),
            filter_mid: BiquadFilter::new(FilterType::BandPass, mid_freq, mid_q, sample_rate),
            filter_hi: BiquadFilter::new(FilterType::BandPass, hi_freq, hi_q, sample_rate),
            flutter_rng: NoiseGen::new(202),
            flutter_phase: 0.0,
            flutter_target: 0.5,
            flutter_current: 0.5,
            // Banyan aerial root whistling: three slightly different resonant frequencies
            whistle_phases: [0.0; 3],
            whistle_freqs: [780.0, 1150.0, 1620.0], // Aeolian tone frequencies
            gust_phase: 0.0,
            gust_speed: 0.1,
        }
    }

    /// Create a Grass vegetation synth.
    pub fn grass(sample_rate: f32) -> Self {
        Self::new(VegetationType::Grass, sample_rate)
    }

    /// Create a Leaves vegetation synth.
    pub fn leaves(sample_rate: f32) -> Self {
        Self::new(VegetationType::Leaves, sample_rate)
    }

    /// Create a BigTree vegetation synth.
    pub fn big_tree(sample_rate: f32) -> Self {
        Self::new(VegetationType::BigTree, sample_rate)
    }

    /// Create a Banyan tree vegetation synth.
    pub fn banyan(sample_rate: f32) -> Self {
        Self::new(VegetationType::Banyan, sample_rate)
    }
}

impl Instrument for Vegetation {
    fn note_on(&mut self, _note: u8, velocity: f32) {
        self.intensity = velocity.clamp(0.0, 1.0);
    }

    fn note_off(&mut self, _note: u8) {
        self.intensity = 0.0;
    }

    fn process(&mut self) -> f32 {
        if self.intensity <= 0.0 {
            return 0.0;
        }

        let dt = 1.0 / self.sample_rate;

        // --- Gust modulation (slow, organic) ---
        self.gust_phase += 2.0 * PI * self.gust_speed * dt;
        if self.gust_phase > 2.0 * PI {
            self.gust_phase -= 2.0 * PI;
            // Randomize next gust speed
            self.gust_speed = 0.05 + self.flutter_rng.white().abs() * 0.2;
        }
        let gust = 0.7 + 0.3 * self.gust_phase.sin();

        // --- Flutter modulation (rapid, random leaf catches) ---
        // Random walk towards a target, creating intermittent emphasis
        let flutter_rate = match self.veg_type {
            VegetationType::Grass => 20.0,   // Many small blades, fast flutter
            VegetationType::Leaves => 8.0,   // Medium flutter
            VegetationType::BigTree => 3.0,  // Slow, heavy branches
            VegetationType::Banyan => 12.0,  // Dense canopy, moderate
        };

        self.flutter_phase += flutter_rate * dt;
        if self.flutter_phase >= 1.0 {
            self.flutter_phase = 0.0;
            self.flutter_target = 0.3 + self.flutter_rng.white().abs() * 0.7;
        }
        // Smooth towards target
        self.flutter_current += (self.flutter_target - self.flutter_current) * 0.01;

        // --- Base noise ---
        let pink = self.pink.next_sample();
        let white = self.white_rng.white();

        // Mix ratio depends on vegetation type
        let (lo_gain, mid_gain, hi_gain) = match self.veg_type {
            VegetationType::Grass => {
                // Grass: mostly high frequencies, thin sound
                (0.1, 0.3, 0.6 + 0.3 * self.intensity)
            }
            VegetationType::Leaves => {
                // Leaves: mid-range dominant with flutter
                (0.15, 0.5 * self.flutter_current, 0.3)
            }
            VegetationType::BigTree => {
                // Big tree: low-frequency dominant, deep whoosh
                (0.6, 0.25, 0.1 * self.intensity)
            }
            VegetationType::Banyan => {
                // Banyan: full range, complex
                (0.25, 0.35, 0.3)
            }
        };

        let noise = pink * 0.7 + white * 0.3;
        let lo = self.filter_lo.process(noise) * lo_gain;
        let mid = self.filter_mid.process(noise) * mid_gain;
        let hi = self.filter_hi.process(noise) * hi_gain;

        let mut out = (lo + mid + hi) * gust * self.intensity;

        // --- Banyan-specific: aerial root whistling ---
        if self.veg_type == VegetationType::Banyan && self.intensity > 0.3 {
            let whistle_strength = (self.intensity - 0.3) / 0.7; // 0 at 0.3, 1 at 1.0
            let mut whistle = 0.0;

            for i in 0..3 {
                // Aeolian tone: frequency proportional to wind speed
                let freq = self.whistle_freqs[i] * (0.5 + self.intensity);
                self.whistle_phases[i] += 2.0 * PI * freq * dt;
                if self.whistle_phases[i] > 2.0 * PI {
                    self.whistle_phases[i] -= 2.0 * PI;
                }
                let gains = [0.05, 0.03, 0.02];
                whistle += self.whistle_phases[i].sin() * gains[i];
            }

            // Whistle is intermittent — modulated by flutter
            out += whistle * whistle_strength * self.flutter_current * gust;
        }

        out.clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        match self.veg_type {
            VegetationType::Grass => "Wind: Grass",
            VegetationType::Leaves => "Wind: Leaves",
            VegetationType::BigTree => "Wind: Big Tree",
            VegetationType::Banyan => "Wind: Banyan",
        }
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
    }
}
