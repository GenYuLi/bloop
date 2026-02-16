use std::f32::consts::PI;

use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::noise::{NoiseGen, PinkNoise};
use crate::synth::instrument::Instrument;

/// Wind/breeze synthesizer using turbulent flow modeling.
///
/// The physics:
/// - Wind noise comes from turbulent airflow (Kolmogorov spectrum)
/// - Low wind speed: dominated by low frequencies, soft whoosh
/// - High wind speed: broader spectrum, more high-frequency hiss
/// - Gusts are modeled as slow amplitude + spectral modulation
///
/// The `intensity` parameter maps to wind speed:
/// 0.0 = still air, 0.3 = gentle breeze, 0.6 = moderate wind, 1.0 = strong wind
pub struct Wind {
    sample_rate: f32,
    intensity: f32,

    // Noise sources
    pink: PinkNoise,
    white_rng: NoiseGen,

    // Spectral shaping filters
    lp_filter: BiquadFilter,    // Cuts harsh highs at low wind speeds
    bp_filter: BiquadFilter,    // Emphasizes the "whoosh" band
    hp_filter: BiquadFilter,    // Adds hiss at high wind speeds

    // Gust modulation
    gust_phase: f32,
    gust_rng: NoiseGen,
    gust_freq: f32,             // How fast gusts come and go
    gust_depth: f32,            // How much volume variation
}

impl Wind {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            intensity: 0.3,
            pink: PinkNoise::new(77),
            white_rng: NoiseGen::new(88),
            lp_filter: BiquadFilter::new(FilterType::LowPass, 800.0, 0.5, sample_rate),
            bp_filter: BiquadFilter::new(FilterType::BandPass, 400.0, 0.3, sample_rate),
            hp_filter: BiquadFilter::new(FilterType::HighPass, 2000.0, 0.5, sample_rate),
            gust_phase: 0.0,
            gust_rng: NoiseGen::new(99),
            gust_freq: 0.15,   // ~one gust every 6-7 seconds
            gust_depth: 0.4,
        }
    }

    fn update_filters_for_intensity(&mut self) {
        // Higher wind → higher LP cutoff (more high frequencies)
        let lp_cutoff = 400.0 + 3000.0 * self.intensity;
        self.lp_filter.set_params(lp_cutoff, 0.5, self.sample_rate);

        // Whoosh band moves up with wind speed
        let bp_center = 200.0 + 600.0 * self.intensity;
        self.bp_filter.set_params(bp_center, 0.4, self.sample_rate);
    }
}

impl Instrument for Wind {
    fn note_on(&mut self, _note: u8, velocity: f32) {
        self.intensity = velocity.clamp(0.0, 1.0);
        self.update_filters_for_intensity();
    }

    fn note_off(&mut self, _note: u8) {
        self.intensity = 0.0;
    }

    fn process(&mut self) -> f32 {
        if self.intensity <= 0.0 {
            return 0.0;
        }

        let dt = 1.0 / self.sample_rate;

        // Gust modulation: slow sine + random variation
        self.gust_phase += 2.0 * PI * self.gust_freq * dt;
        if self.gust_phase > 2.0 * PI {
            self.gust_phase -= 2.0 * PI;
        }
        // Slow random walk for gust variation
        let gust_random = self.gust_rng.white() * 0.001;
        self.gust_freq = (self.gust_freq + gust_random).clamp(0.05, 0.5);

        let gust_mod = 1.0 + self.gust_depth * self.gust_phase.sin();

        // Base noise: blend of pink (low wind) and white (high wind)
        let pink = self.pink.next_sample();
        let white = self.white_rng.white();
        let blend = self.intensity; // More white noise at higher wind
        let raw_noise = pink * (1.0 - blend * 0.5) + white * blend * 0.3;

        // Apply spectral shaping
        let shaped_low = self.lp_filter.process(raw_noise);
        let shaped_mid = self.bp_filter.process(raw_noise) * 0.5;
        let shaped_high = self.hp_filter.process(raw_noise) * self.intensity * 0.3;

        let wind = (shaped_low + shaped_mid + shaped_high) * gust_mod * self.intensity;

        wind.clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        "Wind"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.update_filters_for_intensity();
        self.hp_filter.set_params(2000.0, 0.5, rate);
    }
}
