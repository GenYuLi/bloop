use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::noise::{NoiseGen, PinkNoise};
use crate::synth::instrument::Instrument;
use crate::synth::water_drop::WaterDrop;

/// Rain synthesizer — a combination of:
/// 1. Dense random water drops (using WaterDrop) with Poisson timing
/// 2. Thick ambient filtered noise (rain "wash" / "shhh" sound)
/// 3. Additional broadband patter layer for realism
///
/// Real rain is dominated by the ambient wash, not individual drops.
/// The wash comes from thousands of distant, unresolvable impacts.
pub struct Rain {
    sample_rate: f32,
    intensity: f32,
    water_drop: WaterDrop,
    ambient_noise: PinkNoise,
    /// Broadband wash: LP shapes the upper cutoff
    ambient_lp: BiquadFilter,
    /// Remove subsonic rumble
    ambient_hp: BiquadFilter,
    /// Mid-frequency patter layer — the "body" of rain
    patter_noise: PinkNoise,
    patter_bp: BiquadFilter,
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
            // Wide LP — rain has significant energy up to ~8 kHz
            ambient_lp: BiquadFilter::new(FilterType::LowPass, 8000.0, 0.5, sample_rate),
            ambient_hp: BiquadFilter::new(FilterType::HighPass, 150.0, 0.5, sample_rate),
            // Mid-frequency patter layer: 1-4 kHz is the "shhh" band
            patter_noise: PinkNoise::new(77),
            patter_bp: BiquadFilter::new(FilterType::BandPass, 2500.0, 0.6, sample_rate),
            drop_rng: NoiseGen::new(123),
            samples_until_next_drop: 0,
        };
        rain.schedule_next_drop();
        rain
    }

    pub fn set_intensity(&mut self, intensity: f32) {
        self.intensity = intensity.clamp(0.0, 1.0);
    }

    /// Schedule the next raindrop using exponential inter-arrival time.
    fn schedule_next_drop(&mut self) {
        if self.intensity <= 0.0 {
            self.samples_until_next_drop = u32::MAX;
            return;
        }
        // Much denser: 15-150 drops/s (was 5-80)
        let drops_per_second = 15.0 + 135.0 * self.intensity * self.intensity;
        let mean_interval = self.sample_rate / drops_per_second;

        let u = self.drop_rng.white().abs().max(0.001);
        let interval = -u.ln() * mean_interval;
        self.samples_until_next_drop = interval as u32;
    }
}

impl Instrument for Rain {
    fn note_on(&mut self, _note: u8, velocity: f32) {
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
                // Wider pitch range (MIDI 50-100) for varied drop sizes
                let note_offset = (self.drop_rng.white() * 25.0) as i32;
                let note = (75 + note_offset).clamp(50, 100) as u8;
                // Quieter individual drops — they blend into the wash
                let vel = 0.05 + self.drop_rng.white().abs() * 0.15;
                self.water_drop.note_on(note, vel);
                self.schedule_next_drop();
            } else {
                self.samples_until_next_drop -= 1;
            }
        }

        // Individual drops (quiet, subtle)
        let drops = self.water_drop.process();

        // Ambient wash: the dominant rain sound — shaped pink noise
        let noise = self.ambient_noise.next_sample();
        let washed = self.ambient_lp.process(noise);
        let washed = self.ambient_hp.process(washed);
        // Rain wash is loud relative to individual drops
        let ambient = washed * self.intensity * 0.35;

        // Mid-frequency patter: adds the "shhh" character
        let patter = self.patter_noise.next_sample();
        let patter_shaped = self.patter_bp.process(patter);
        let patter_out = patter_shaped * self.intensity * 0.20;

        (drops + ambient + patter_out).clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        "Rain"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.water_drop.set_sample_rate(rate);
        self.ambient_lp.set_params(8000.0, 0.5, rate);
        self.ambient_hp.set_params(150.0, 0.5, rate);
        self.patter_bp.set_params(2500.0, 0.6, rate);
    }
}
