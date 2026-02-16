use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::noise::{NoiseGen, PinkNoise};
use crate::synth::instrument::Instrument;
use crate::synth::water_drop::WaterDrop;

/// Rain synthesizer — a combination of:
/// 1. Discrete random water drops (using WaterDrop) with Poisson timing
/// 2. Ambient filtered noise (rain "wash" sound)
///
/// The drops use a Poisson process for natural-sounding random timing,
/// rather than periodic checks which sound mechanical.
pub struct Rain {
    sample_rate: f32,
    intensity: f32,
    water_drop: WaterDrop,
    ambient_noise: PinkNoise,
    ambient_lp: BiquadFilter,
    ambient_hp: BiquadFilter,
    drop_rng: NoiseGen,
    /// Samples until next drop (Poisson process)
    samples_until_next_drop: u32,
}

impl Rain {
    pub fn new(sample_rate: f32) -> Self {
        let mut rain = Self {
            sample_rate,
            intensity: 0.5,
            water_drop: WaterDrop::new(sample_rate),
            ambient_noise: PinkNoise::new(42),
            // Shape ambient noise: low-pass removes harsh highs,
            // high-pass removes rumble, leaving a natural rain wash
            ambient_lp: BiquadFilter::new(FilterType::LowPass, 4000.0, 0.5, sample_rate),
            ambient_hp: BiquadFilter::new(FilterType::HighPass, 200.0, 0.5, sample_rate),
            drop_rng: NoiseGen::new(123),
            samples_until_next_drop: 0,
        };
        rain.schedule_next_drop();
        rain
    }

    pub fn set_intensity(&mut self, intensity: f32) {
        self.intensity = intensity.clamp(0.0, 1.0);
    }

    /// Schedule the next raindrop using exponential inter-arrival time
    /// (Poisson process). Higher intensity = shorter intervals.
    fn schedule_next_drop(&mut self) {
        if self.intensity <= 0.0 {
            self.samples_until_next_drop = u32::MAX;
            return;
        }
        // Average drops per second scales with intensity squared
        // (light rain: ~5 drops/s, heavy rain: ~80 drops/s)
        let drops_per_second = 5.0 + 75.0 * self.intensity * self.intensity;
        let mean_interval = self.sample_rate / drops_per_second;

        // Exponential distribution: -ln(U) * mean, where U ~ Uniform(0,1)
        let u = self.drop_rng.white().abs().max(0.001);
        let interval = -u.ln() * mean_interval;
        self.samples_until_next_drop = interval as u32;
    }
}

impl Instrument for Rain {
    fn note_on(&mut self, _note: u8, velocity: f32) {
        // For rain, note_on sets the intensity
        self.set_intensity(velocity);
        self.schedule_next_drop();
    }

    fn note_off(&mut self, _note: u8) {
        self.set_intensity(0.0);
    }

    fn process(&mut self) -> f32 {
        // Poisson-timed drops
        if self.intensity > 0.0 {
            if self.samples_until_next_drop == 0 {
                // Spawn a raindrop with randomized pitch and velocity
                let note_offset = (self.drop_rng.white() * 20.0) as i32;
                let note = (72 + note_offset).clamp(60, 96) as u8;
                let vel = 0.1 + self.drop_rng.white().abs() * 0.3;
                self.water_drop.note_on(note, vel);
                self.schedule_next_drop();
            } else {
                self.samples_until_next_drop -= 1;
            }
        }

        // Drops
        let drops = self.water_drop.process();

        // Ambient noise layer: shaped pink noise for the "wash" of rain
        let noise = self.ambient_noise.next_sample();
        let shaped = self.ambient_lp.process(noise);
        let shaped = self.ambient_hp.process(shaped);
        let ambient = shaped * self.intensity * 0.15;

        (drops + ambient).clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        "Rain"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.water_drop.set_sample_rate(rate);
        self.ambient_lp.set_params(4000.0, 0.5, rate);
        self.ambient_hp.set_params(200.0, 0.5, rate);
    }
}
