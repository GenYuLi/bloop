use std::f32::consts::PI;

use crate::dsp::filter::{BiquadFilter, FilterType, OnePole};
use crate::dsp::noise::{NoiseGen, PinkNoise};
use crate::synth::instrument::Instrument;

/// Wind/breeze synthesizer using turbulent flow modeling.
///
/// Key improvements for natural sound:
/// - Multiple pink noise sources for decorrelation (avoids "static" quality)
/// - Smooth spectral shaping with gentle filter slopes
/// - Slow, organic gust modulation with multiple overlapping LFOs
/// - Intensity controls both spectral content and amplitude naturally
pub struct Wind {
    sample_rate: f32,
    dt: f32,
    intensity: f32,

    // Two decorrelated pink noise sources for richer texture
    pink1: PinkNoise,
    pink2: PinkNoise,
    white_rng: NoiseGen,

    // Spectral shaping: gentler slopes for natural sound
    lp_main: BiquadFilter,     // Main shape: controls overall brightness
    bp_whoosh: BiquadFilter,   // "Whoosh" body: mid-frequency presence
    hp_hiss: BiquadFilter,     // High-frequency hiss layer
    smoothing: OnePole,        // Smooth out harsh transients

    // Multi-rate gust modulation for organic feel
    gust_phase_slow: f32,      // ~0.08 Hz — major swells
    gust_phase_med: f32,       // ~0.25 Hz — medium gusts
    gust_phase_fast: f32,      // ~0.7 Hz — micro turbulence
    gust_rng: NoiseGen,

    // Intensity smoothing to avoid clicks
    target_intensity: f32,
    smooth_intensity: f32,
}

impl Wind {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            dt: 1.0 / sample_rate,
            intensity: 0.3,
            pink1: PinkNoise::new(77),
            pink2: PinkNoise::new(203),
            white_rng: NoiseGen::new(88),
            lp_main: BiquadFilter::new(FilterType::LowPass, 1200.0, 0.707, sample_rate),
            bp_whoosh: BiquadFilter::new(FilterType::BandPass, 500.0, 0.5, sample_rate),
            hp_hiss: BiquadFilter::new(FilterType::HighPass, 3000.0, 0.5, sample_rate),
            smoothing: OnePole::new(0.3),
            gust_phase_slow: 0.0,
            gust_phase_med: 0.3,
            gust_phase_fast: 0.7,
            gust_rng: NoiseGen::new(99),
            target_intensity: 0.3,
            smooth_intensity: 0.0,
        }
    }

    fn update_filters_for_intensity(&mut self) {
        let i = self.smooth_intensity;
        // LP cutoff rises with wind speed: 600 Hz (still) → 6000 Hz (strong)
        let lp_cutoff = 600.0 + 5400.0 * i;
        self.lp_main.set_params(lp_cutoff, 0.707, self.sample_rate);

        // Whoosh band center rises: 300 Hz (breeze) → 1200 Hz (strong)
        let bp_center = 300.0 + 900.0 * i;
        self.bp_whoosh.set_params(bp_center, 0.5, self.sample_rate);
    }
}

impl Instrument for Wind {
    fn note_on(&mut self, _note: u8, velocity: f32) {
        self.target_intensity = velocity.clamp(0.0, 1.0);
        self.intensity = self.target_intensity;
    }

    fn note_off(&mut self, _note: u8) {
        self.target_intensity = 0.0;
        self.intensity = 0.0;
    }

    fn process(&mut self) -> f32 {
        // Smooth intensity transitions to avoid clicks
        self.smooth_intensity += (self.target_intensity - self.smooth_intensity) * 0.0001;
        let i = self.smooth_intensity;

        if i <= 0.001 {
            return 0.0;
        }

        let dt = self.dt;

        // Update filters periodically (not every sample for efficiency)
        // Approximate: update when intensity changes noticeably
        self.update_filters_for_intensity();

        // Multi-rate gust modulation for organic feel
        self.gust_phase_slow += 2.0 * PI * 0.08 * dt;
        self.gust_phase_med += 2.0 * PI * 0.25 * dt;
        self.gust_phase_fast += 2.0 * PI * 0.7 * dt;
        if self.gust_phase_slow > 2.0 * PI { self.gust_phase_slow -= 2.0 * PI; }
        if self.gust_phase_med > 2.0 * PI { self.gust_phase_med -= 2.0 * PI; }
        if self.gust_phase_fast > 2.0 * PI { self.gust_phase_fast -= 2.0 * PI; }

        // Slight random walk on slow gust rate
        let walk = self.gust_rng.white() * 0.0002;
        self.gust_phase_slow += walk;

        // Composite gust: slow dominates, medium adds variation, fast adds texture
        let gust = 1.0
            + 0.30 * self.gust_phase_slow.sin()
            + 0.15 * self.gust_phase_med.sin()
            + 0.05 * self.gust_phase_fast.sin();

        // Base noise: two decorrelated pink sources for width
        let p1 = self.pink1.next_sample();
        let p2 = self.pink2.next_sample();
        let white = self.white_rng.white();

        // Blend: pink-dominant at low wind, add white at high wind
        let raw = (p1 + p2) * 0.4 + white * i * 0.15;

        // Apply spectral shaping
        let low_mid = self.lp_main.process(raw);
        let whoosh = self.bp_whoosh.process(raw) * 0.4;
        let hiss = self.hp_hiss.process(raw) * i * i * 0.15; // hiss only at high wind

        let mixed = low_mid + whoosh + hiss;

        // Smooth out any harsh transients
        let smoothed = self.smoothing.process(mixed);

        let wind = smoothed * gust * i;

        wind
    }

    fn name(&self) -> &str {
        "Wind"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.dt = 1.0 / rate;
        self.update_filters_for_intensity();
        self.hp_hiss.set_params(3000.0, 0.5, rate);
    }
}
