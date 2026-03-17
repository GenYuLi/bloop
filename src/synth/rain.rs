use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::noise::{NoiseGen, PinkNoise};
use crate::synth::instrument::{Instrument, ParamDescriptor};
use crate::synth::water_drop::WaterDrop;

/// Default spatial spread: mono (backward compatible)
const DEFAULT_SPATIAL_SPREAD: f32 = 0.0;
/// Ambient wash stereo decorrelation factor (fraction of spatial_spread)
const AMBIENT_DECORRELATION: f32 = 0.3;
/// Patter layer decorrelation factor (fraction of spatial_spread)
const PATTER_DECORRELATION: f32 = 0.2;

/// Rain synthesizer — a combination of:
/// 1. Dense random water drops (using WaterDrop) with Poisson timing
/// 2. Thick ambient filtered noise (rain "wash" / "shhh" sound)
/// 3. Additional broadband patter layer for realism
///
/// Real rain is dominated by the ambient wash, not individual drops.
/// The wash comes from thousands of distant, unresolvable impacts.
///
/// Stereo: `spatial_spread` (0.0–1.0) controls how wide raindrops are
/// distributed across the stereo field. Two WaterDrop instances receive
/// drops randomly, panned left and right by constant-power pan law.
pub struct Rain {
    sample_rate: f32,
    intensity: f32,
    /// Left-biased drop generator
    water_drop_l: WaterDrop,
    /// Right-biased drop generator
    water_drop_r: WaterDrop,
    /// Ambient wash noise (left channel)
    ambient_noise_l: PinkNoise,
    /// Ambient wash noise (right channel, decorrelated)
    ambient_noise_r: PinkNoise,
    /// Broadband wash: LP shapes the upper cutoff (left)
    ambient_lp_l: BiquadFilter,
    /// Remove subsonic rumble (left)
    ambient_hp_l: BiquadFilter,
    /// Broadband wash: LP shapes the upper cutoff (right)
    ambient_lp_r: BiquadFilter,
    /// Remove subsonic rumble (right)
    ambient_hp_r: BiquadFilter,
    /// Mid-frequency patter layer — the "body" of rain (left)
    patter_noise_l: PinkNoise,
    /// Mid-frequency patter layer (right, decorrelated)
    patter_noise_r: PinkNoise,
    patter_bp_l: BiquadFilter,
    patter_bp_r: BiquadFilter,
    drop_rng: NoiseGen,
    /// RNG for stereo pan assignment of drops
    pan_rng: NoiseGen,
    /// Samples until next drop (Poisson process)
    samples_until_next_drop: u32,
    /// How wide raindrops are spread in stereo (0.0 = mono, 1.0 = full width)
    spatial_spread: f32,
}

impl Rain {
    pub fn new(sample_rate: f32) -> Self {
        let mut rain = Self {
            sample_rate,
            intensity: 0.5,
            water_drop_l: WaterDrop::new(sample_rate),
            water_drop_r: WaterDrop::new(sample_rate),
            // Decorrelated pink noise pairs (different seeds)
            ambient_noise_l: PinkNoise::new(42),
            ambient_noise_r: PinkNoise::new(57),
            ambient_lp_l: BiquadFilter::new(FilterType::LowPass, 8000.0, 0.5, sample_rate),
            ambient_hp_l: BiquadFilter::new(FilterType::HighPass, 150.0, 0.5, sample_rate),
            ambient_lp_r: BiquadFilter::new(FilterType::LowPass, 8000.0, 0.5, sample_rate),
            ambient_hp_r: BiquadFilter::new(FilterType::HighPass, 150.0, 0.5, sample_rate),
            patter_noise_l: PinkNoise::new(77),
            patter_noise_r: PinkNoise::new(91),
            patter_bp_l: BiquadFilter::new(FilterType::BandPass, 2500.0, 0.6, sample_rate),
            patter_bp_r: BiquadFilter::new(FilterType::BandPass, 2500.0, 0.6, sample_rate),
            drop_rng: NoiseGen::new(123),
            pan_rng: NoiseGen::new(456),
            samples_until_next_drop: 0,
            spatial_spread: DEFAULT_SPATIAL_SPREAD,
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

    /// Constant-power pan law. `pan` in 0.0 (left) to 1.0 (right).
    /// Returns (left_gain, right_gain).
    /// At pan=0.5 (center), both channels get equal gain of ~0.707 (-3dB).
    #[inline]
    fn constant_power_pan(pan: f32) -> (f32, f32) {
        let angle = pan * std::f32::consts::FRAC_PI_2;
        (angle.cos(), angle.sin())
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
        let [l, r] = self.process_stereo();
        (l + r) * 0.5
    }

    fn is_stereo(&self) -> bool {
        true
    }

    fn process_stereo(&mut self) -> [f32; 2] {
        // Poisson-timed drops — randomly assign to L or R WaterDrop
        if self.intensity > 0.0 {
            if self.samples_until_next_drop == 0 {
                // Wider pitch range (MIDI 50-100) for varied drop sizes
                let note_offset = (self.drop_rng.white() * 25.0) as i32;
                let note = (75 + note_offset).clamp(50, 100) as u8;
                // Quieter individual drops — they blend into the wash
                let vel = 0.05 + self.drop_rng.white().abs() * 0.15;

                // Randomly assign this drop to left or right WaterDrop
                let side = self.pan_rng.white();
                if side >= 0.0 {
                    self.water_drop_l.note_on(note, vel);
                } else {
                    self.water_drop_r.note_on(note, vel);
                }
                self.schedule_next_drop();
            } else {
                self.samples_until_next_drop -= 1;
            }
        }

        // Process both drop generators
        let drops_l_mono = self.water_drop_l.process();
        let drops_r_mono = self.water_drop_r.process();

        // Pan the two drop generators based on spatial_spread
        // At spread=0: both center-panned (pan=0.5)
        // At spread=1: L generator panned full-left (pan=0), R generator full-right (pan=1)
        let pan_l = 0.5 - self.spatial_spread * 0.5; // 0.5 → 0.0
        let pan_r = 0.5 + self.spatial_spread * 0.5; // 0.5 → 1.0

        let (dl_left, dl_right) = Self::constant_power_pan(pan_l);
        let (dr_left, dr_right) = Self::constant_power_pan(pan_r);

        let drops_out_l = drops_l_mono * dl_left + drops_r_mono * dr_left;
        let drops_out_r = drops_l_mono * dl_right + drops_r_mono * dr_right;

        // Ambient wash: the dominant rain sound — shaped pink noise
        // Use decorrelated noise for L/R at full spread; blend toward mono at spread=0
        let noise_l = self.ambient_noise_l.next_sample();
        let noise_r = self.ambient_noise_r.next_sample();
        let decorr = self.spatial_spread * AMBIENT_DECORRELATION;
        // Crossfade: at decorr=0, both channels get noise_l (mono).
        // At decorr=1, each channel gets its own noise.
        let wash_src_l = noise_l;
        let wash_src_r = noise_r * decorr + noise_l * (1.0 - decorr);

        let washed_l = self.ambient_hp_l.process(self.ambient_lp_l.process(wash_src_l));
        let washed_r = self.ambient_hp_r.process(self.ambient_lp_r.process(wash_src_r));
        // Rain wash is loud relative to individual drops
        let ambient_l = washed_l * self.intensity * 0.35;
        let ambient_r = washed_r * self.intensity * 0.35;

        // Mid-frequency patter: adds the "shhh" character
        let patter_l_raw = self.patter_noise_l.next_sample();
        let patter_r_raw = self.patter_noise_r.next_sample();
        let patter_decorr = self.spatial_spread * PATTER_DECORRELATION;
        let patter_src_l = patter_l_raw;
        let patter_src_r = patter_r_raw * patter_decorr + patter_l_raw * (1.0 - patter_decorr);

        let patter_out_l = self.patter_bp_l.process(patter_src_l) * self.intensity * 0.20;
        let patter_out_r = self.patter_bp_r.process(patter_src_r) * self.intensity * 0.20;

        [
            drops_out_l + ambient_l + patter_out_l,
            drops_out_r + ambient_r + patter_out_r,
        ]
    }

    fn process_block_stereo(&mut self, output: &mut [f32]) {
        let frames = output.len() / 2;
        for i in 0..frames {
            let [l, r] = self.process_stereo();
            output[i * 2] = l;
            output[i * 2 + 1] = r;
        }
    }

    fn name(&self) -> &str {
        "Rain"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.water_drop_l.set_sample_rate(rate);
        self.water_drop_r.set_sample_rate(rate);
        self.ambient_lp_l.set_params(8000.0, 0.5, rate);
        self.ambient_hp_l.set_params(150.0, 0.5, rate);
        self.ambient_lp_r.set_params(8000.0, 0.5, rate);
        self.ambient_hp_r.set_params(150.0, 0.5, rate);
        self.patter_bp_l.set_params(2500.0, 0.6, rate);
        self.patter_bp_r.set_params(2500.0, 0.6, rate);
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "intensity",
                name: "Intensity",
                min: 0.0,
                max: 1.0,
                default: 0.5,
                value: self.intensity,
                unit: "",
                step: 0.01,
            },
            ParamDescriptor {
                id: "spatial_spread",
                name: "Spatial Spread",
                min: 0.0,
                max: 1.0,
                default: DEFAULT_SPATIAL_SPREAD,
                value: self.spatial_spread,
                unit: "",
                step: 0.01,
            },
        ]
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            "intensity" => {
                self.set_intensity(value);
                Ok(())
            }
            "spatial_spread" => {
                self.spatial_spread = value.clamp(0.0, 1.0);
                Ok(())
            }
            _ => Err(format!("Unknown parameter: {}", id)),
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "intensity" => Some(self.intensity),
            "spatial_spread" => Some(self.spatial_spread),
            _ => None,
        }
    }
}
