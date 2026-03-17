use crate::dsp::filter::{BiquadFilter, FilterType, OnePole};
use crate::dsp::noise::{NoiseGen, PinkNoise};
use crate::synth::instrument::{Instrument, ParamDescriptor};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Default wind intensity (0.0 = calm, 1.0 = gale)
const DEFAULT_INTENSITY: f32 = 0.3;

// --- Turbulence spectrum (Kolmogorov -5/3 approximation) ---

/// Base LP cutoff for turbulence cascade stage 1 (Hz).
/// Each successive stage uses a lower cutoff to approximate -5/3 roll-off.
const TURB_CASCADE_FREQ_1: f32 = 4000.0;

/// LP cutoff for turbulence cascade stage 2 (Hz)
const TURB_CASCADE_FREQ_2: f32 = 1600.0;

/// LP cutoff for turbulence cascade stage 3 (Hz)
const TURB_CASCADE_FREQ_3: f32 = 600.0;

/// Default Q for cascade LP filters (Butterworth)
const TURB_CASCADE_Q: f32 = 0.707;

/// Mix level for cascade stage 1 (most high-freq content)
const TURB_MIX_STAGE_1: f32 = 0.5;

/// Mix level for cascade stage 2 (mid-freq content)
const TURB_MIX_STAGE_2: f32 = 0.35;

/// Mix level for cascade stage 3 (low rumble)
const TURB_MIX_STAGE_3: f32 = 0.15;

/// Default turbulence parameter (0.0 = raw pink, 1.0 = full Kolmogorov cascade)
const DEFAULT_TURBULENCE: f32 = 0.5;

// --- Spectral centroid / wind speed ---

/// LP cutoff at zero intensity (Hz) — very muffled
const LP_CUTOFF_MIN: f32 = 400.0;

/// LP cutoff at full intensity (Hz) — bright, exposed
const LP_CUTOFF_MAX: f32 = 8000.0;

/// Whoosh band center at zero intensity (Hz)
const WHOOSH_CENTER_MIN: f32 = 200.0;

/// Whoosh band center at full intensity (Hz)
const WHOOSH_CENTER_MAX: f32 = 1500.0;

/// Whoosh bandpass Q
const WHOOSH_Q: f32 = 0.5;

/// High-pass cutoff for hiss layer (Hz)
const HISS_HP_FREQ: f32 = 3000.0;

/// Hiss HP Q
const HISS_HP_Q: f32 = 0.5;

/// Hiss amplitude scales as intensity squared
const HISS_LEVEL: f32 = 0.15;

/// Mix level for whoosh band
const WHOOSH_MIX: f32 = 0.4;

// --- Aeolian tone (vortex whistling) ---

/// Default whistle amount (0.0 = none, 1.0 = prominent)
const DEFAULT_WHISTLE_AMOUNT: f32 = 0.2;

/// Default whistle center frequency (Hz)
const DEFAULT_WHISTLE_FREQ: f32 = 800.0;

/// Minimum whistle frequency (Hz)
const WHISTLE_FREQ_MIN: f32 = 100.0;

/// Maximum whistle frequency (Hz)
const WHISTLE_FREQ_MAX: f32 = 2000.0;

/// Q factor for aeolian whistle resonators — narrow peaks like real vortex tones
const WHISTLE_Q: f32 = 15.0;

/// Second whistle resonator sits at this ratio above the first (approx minor 6th)
const WHISTLE_HARMONIC_RATIO: f32 = 1.58;

/// Second whistle resonator relative amplitude
const WHISTLE_HARMONIC_LEVEL: f32 = 0.5;

/// Whistle frequency modulation depth from wind speed (Hz per unit intensity)
const WHISTLE_SPEED_SHIFT: f32 = 400.0;

// --- Ornstein-Uhlenbeck gust process ---

/// OU mean-reversion rate (theta). Higher = faster return to mean.
/// ~0.5 gives natural ~2 second gust cycles.
const OU_THETA: f32 = 0.5;

/// OU mean level (mu). The gust multiplier reverts toward this.
const OU_MU: f32 = 1.0;

/// OU volatility (sigma). Controls amplitude of random fluctuations.
const OU_SIGMA: f32 = 0.4;

/// Default gust variability (0.0 = steady, 1.0 = very gusty)
const DEFAULT_GUST_VARIABILITY: f32 = 0.5;

// --- Intensity smoothing ---

/// Smoothing coefficient for intensity transitions (per-sample).
/// ~0.0001 at 44.1kHz gives ~0.2s rise time, avoiding clicks.
const INTENSITY_SMOOTH_COEFF: f32 = 0.0001;

/// Silence threshold — below this, output is zero to save CPU
const SILENCE_THRESHOLD: f32 = 0.001;

/// White noise mix per unit intensity (more white = brighter at high wind)
const WHITE_MIX_PER_INTENSITY: f32 = 0.15;

/// Pink noise base mix level (two sources blended)
const PINK_MIX: f32 = 0.4;

/// OnePole smoothing coefficient for output transient removal
const OUTPUT_SMOOTH_COEFF: f32 = 0.3;

/// Filter update interval in samples — avoids recalculating biquad coefficients
/// every sample. 64 samples at 44.1kHz = ~1.5ms, fast enough for smooth modulation.
const FILTER_UPDATE_INTERVAL: u32 = 64;

// ---------------------------------------------------------------------------
// Struct
// ---------------------------------------------------------------------------

/// Wind/breeze synthesizer using turbulent flow modeling.
///
/// Physical basis:
/// - **Kolmogorov cascade**: Turbulent energy follows a -5/3 power-law spectrum.
///   Three cascaded LP filters approximate this roll-off from pink noise.
/// - **Aeolian tones**: Wind past edges/gaps creates vortex shedding at
///   frequency proportional to wind speed (Strouhal relation).
/// - **Ornstein-Uhlenbeck gusts**: Natural wind speed follows a mean-reverting
///   stochastic process, not a periodic sine wave.
/// - **Spectral centroid shift**: Faster wind produces higher-frequency content
///   (LP cutoff tracks intensity).
pub struct Wind {
    sample_rate: f32,
    dt: f32,
    intensity: f32,

    // --- Noise sources ---
    /// Two decorrelated pink noise sources for richer texture
    pink1: PinkNoise,
    pink2: PinkNoise,
    /// White noise for high-wind brightness
    white_rng: NoiseGen,

    // --- Turbulence cascade (Kolmogorov -5/3 approximation) ---
    turb_lp1: BiquadFilter,
    turb_lp2: BiquadFilter,
    turb_lp3: BiquadFilter,

    // --- Spectral shaping ---
    /// Main LP: cutoff tracks wind speed for spectral centroid shift
    lp_main: BiquadFilter,
    /// Mid-frequency "whoosh" presence
    bp_whoosh: BiquadFilter,
    /// High-frequency hiss layer
    hp_hiss: BiquadFilter,
    /// Output transient smoother
    smoothing: OnePole,

    // --- Aeolian whistle resonators ---
    whistle_bp1: BiquadFilter,
    whistle_bp2: BiquadFilter,

    // --- Ornstein-Uhlenbeck gust state ---
    ou_state: f32,
    ou_rng: NoiseGen,

    // --- Intensity smoothing ---
    target_intensity: f32,
    smooth_intensity: f32,

    // --- Filter update counter ---
    filter_counter: u32,

    // --- Editable parameters ---
    turbulence: f32,
    whistle_amount: f32,
    whistle_freq: f32,
    gust_variability: f32,
}

// ---------------------------------------------------------------------------
// impl Wind
// ---------------------------------------------------------------------------

impl Wind {
    pub fn new(sample_rate: f32) -> Self {
        let dt = 1.0 / sample_rate;
        Self {
            sample_rate,
            dt,
            intensity: DEFAULT_INTENSITY,

            pink1: PinkNoise::new(77),
            pink2: PinkNoise::new(203),
            white_rng: NoiseGen::new(88),

            // Turbulence cascade filters
            turb_lp1: BiquadFilter::new(FilterType::LowPass, TURB_CASCADE_FREQ_1, TURB_CASCADE_Q, sample_rate),
            turb_lp2: BiquadFilter::new(FilterType::LowPass, TURB_CASCADE_FREQ_2, TURB_CASCADE_Q, sample_rate),
            turb_lp3: BiquadFilter::new(FilterType::LowPass, TURB_CASCADE_FREQ_3, TURB_CASCADE_Q, sample_rate),

            // Spectral shaping
            lp_main: BiquadFilter::new(FilterType::LowPass, LP_CUTOFF_MIN, TURB_CASCADE_Q, sample_rate),
            bp_whoosh: BiquadFilter::new(FilterType::BandPass, WHOOSH_CENTER_MIN, WHOOSH_Q, sample_rate),
            hp_hiss: BiquadFilter::new(FilterType::HighPass, HISS_HP_FREQ, HISS_HP_Q, sample_rate),
            smoothing: OnePole::new(OUTPUT_SMOOTH_COEFF),

            // Aeolian whistle resonators
            whistle_bp1: BiquadFilter::new(FilterType::BandPass, DEFAULT_WHISTLE_FREQ, WHISTLE_Q, sample_rate),
            whistle_bp2: BiquadFilter::new(
                FilterType::BandPass,
                DEFAULT_WHISTLE_FREQ * WHISTLE_HARMONIC_RATIO,
                WHISTLE_Q,
                sample_rate,
            ),

            // OU gust process
            ou_state: OU_MU,
            ou_rng: NoiseGen::new(99),

            target_intensity: DEFAULT_INTENSITY,
            smooth_intensity: 0.0,

            filter_counter: 0,

            // Editable params
            turbulence: DEFAULT_TURBULENCE,
            whistle_amount: DEFAULT_WHISTLE_AMOUNT,
            whistle_freq: DEFAULT_WHISTLE_FREQ,
            gust_variability: DEFAULT_GUST_VARIABILITY,
        }
    }

    /// Recalculate filter coefficients for current intensity and parameters.
    fn update_filters(&mut self) {
        let i = self.smooth_intensity;

        // LP cutoff rises with wind speed (spectral centroid shift)
        let lp_cutoff = LP_CUTOFF_MIN + (LP_CUTOFF_MAX - LP_CUTOFF_MIN) * i;
        self.lp_main.set_params(lp_cutoff, TURB_CASCADE_Q, self.sample_rate);

        // Whoosh band center rises with wind speed
        let bp_center = WHOOSH_CENTER_MIN + (WHOOSH_CENTER_MAX - WHOOSH_CENTER_MIN) * i;
        self.bp_whoosh.set_params(bp_center, WHOOSH_Q, self.sample_rate);

        // Aeolian whistle: frequency shifts with wind speed (Strouhal relation)
        let whistle_f = (self.whistle_freq + WHISTLE_SPEED_SHIFT * i)
            .clamp(WHISTLE_FREQ_MIN, self.sample_rate * 0.45);
        self.whistle_bp1.set_params(whistle_f, WHISTLE_Q, self.sample_rate);
        let whistle_f2 = (whistle_f * WHISTLE_HARMONIC_RATIO)
            .min(self.sample_rate * 0.45);
        self.whistle_bp2.set_params(whistle_f2, WHISTLE_Q, self.sample_rate);
    }

    /// Ornstein-Uhlenbeck step: mean-reverting stochastic process for gusts.
    #[inline]
    fn ou_step(&mut self) -> f32 {
        let dw = self.ou_rng.white();
        let sigma = OU_SIGMA * self.gust_variability;
        self.ou_state += OU_THETA * (OU_MU - self.ou_state) * self.dt
            + sigma * self.dt.sqrt() * dw;
        // Clamp to prevent extreme excursions
        self.ou_state = self.ou_state.clamp(0.2, 2.5);
        self.ou_state
    }

    /// Generate turbulence-shaped noise using cascaded LP filters.
    /// Approximates Kolmogorov -5/3 energy spectrum roll-off.
    #[inline]
    fn turbulence_noise(&mut self, raw: f32) -> f32 {
        let s1 = self.turb_lp1.process(raw);
        let s2 = self.turb_lp2.process(s1);
        let s3 = self.turb_lp3.process(s2);

        // Blend cascade stages: more stages = steeper roll-off
        let cascade = s1 * TURB_MIX_STAGE_1 + s2 * TURB_MIX_STAGE_2 + s3 * TURB_MIX_STAGE_3;

        // Crossfade between raw pink noise and cascade based on turbulence param
        raw * (1.0 - self.turbulence) + cascade * self.turbulence
    }
}

// ---------------------------------------------------------------------------
// Instrument trait
// ---------------------------------------------------------------------------

impl Instrument for Wind {
    fn note_on(&mut self, _note: u8, velocity: f32) {
        self.target_intensity = velocity.clamp(0.0, 1.0);
        self.intensity = self.target_intensity;
    }

    fn note_off(&mut self, _note: u8) {
        self.target_intensity = 0.0;
        self.intensity = 0.0;
        self.smooth_intensity = 0.0;
    }

    fn process(&mut self) -> f32 {
        // Smooth intensity transitions to avoid clicks
        self.smooth_intensity +=
            (self.target_intensity - self.smooth_intensity) * INTENSITY_SMOOTH_COEFF;
        let i = self.smooth_intensity;

        if i <= SILENCE_THRESHOLD {
            return 0.0;
        }

        // Update filters periodically (not every sample for efficiency)
        self.filter_counter += 1;
        if self.filter_counter >= FILTER_UPDATE_INTERVAL {
            self.filter_counter = 0;
            self.update_filters();
        }

        // --- Ornstein-Uhlenbeck gust modulation ---
        let gust = self.ou_step();

        // --- Base noise: two decorrelated pink sources + white for brightness ---
        let p1 = self.pink1.next_sample();
        let p2 = self.pink2.next_sample();
        let white = self.white_rng.white();
        let raw = (p1 + p2) * PINK_MIX + white * i * WHITE_MIX_PER_INTENSITY;

        // --- Kolmogorov turbulence shaping ---
        let shaped = self.turbulence_noise(raw);

        // --- Spectral shaping ---
        let low_mid = self.lp_main.process(shaped);
        let whoosh = self.bp_whoosh.process(shaped) * WHOOSH_MIX;
        let hiss = self.hp_hiss.process(shaped) * i * i * HISS_LEVEL;

        let mut mixed = low_mid + whoosh + hiss;

        // --- Aeolian whistle (vortex tones) ---
        if self.whistle_amount > 0.001 {
            let w1 = self.whistle_bp1.process(white);
            let w2 = self.whistle_bp2.process(white) * WHISTLE_HARMONIC_LEVEL;
            // Whistle is more audible at higher wind speeds
            let whistle_gain = self.whistle_amount * i * i;
            mixed += (w1 + w2) * whistle_gain;
        }

        // --- Smooth out harsh transients ---
        let smoothed = self.smoothing.process(mixed);

        smoothed * gust * i
    }

    fn name(&self) -> &str {
        "Wind"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.dt = 1.0 / rate;
        // Re-initialize cascade filters at new rate
        self.turb_lp1 = BiquadFilter::new(FilterType::LowPass, TURB_CASCADE_FREQ_1, TURB_CASCADE_Q, rate);
        self.turb_lp2 = BiquadFilter::new(FilterType::LowPass, TURB_CASCADE_FREQ_2, TURB_CASCADE_Q, rate);
        self.turb_lp3 = BiquadFilter::new(FilterType::LowPass, TURB_CASCADE_FREQ_3, TURB_CASCADE_Q, rate);
        self.hp_hiss.set_params(HISS_HP_FREQ, HISS_HP_Q, rate);
        self.update_filters();
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "intensity",
                name: "Intensity",
                min: 0.0,
                max: 1.0,
                default: DEFAULT_INTENSITY,
                value: self.target_intensity,
                unit: "",
                step: 0.01,
            },
            ParamDescriptor {
                id: "turbulence",
                name: "Turbulence",
                min: 0.0,
                max: 1.0,
                default: DEFAULT_TURBULENCE,
                value: self.turbulence,
                unit: "",
                step: 0.01,
            },
            ParamDescriptor {
                id: "whistle_amount",
                name: "Whistle Amount",
                min: 0.0,
                max: 1.0,
                default: DEFAULT_WHISTLE_AMOUNT,
                value: self.whistle_amount,
                unit: "",
                step: 0.01,
            },
            ParamDescriptor {
                id: "whistle_freq",
                name: "Whistle Freq",
                min: WHISTLE_FREQ_MIN,
                max: WHISTLE_FREQ_MAX,
                default: DEFAULT_WHISTLE_FREQ,
                value: self.whistle_freq,
                unit: "Hz",
                step: 10.0,
            },
            ParamDescriptor {
                id: "gust_variability",
                name: "Gust Variability",
                min: 0.0,
                max: 1.0,
                default: DEFAULT_GUST_VARIABILITY,
                value: self.gust_variability,
                unit: "",
                step: 0.01,
            },
        ]
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            "intensity" => {
                let v = value.clamp(0.0, 1.0);
                self.intensity = v;
                self.target_intensity = v;
            }
            "turbulence" => self.turbulence = value.clamp(0.0, 1.0),
            "whistle_amount" => self.whistle_amount = value.clamp(0.0, 1.0),
            "whistle_freq" => {
                self.whistle_freq = value.clamp(WHISTLE_FREQ_MIN, WHISTLE_FREQ_MAX);
                self.filter_counter = FILTER_UPDATE_INTERVAL; // force update
            }
            "gust_variability" => self.gust_variability = value.clamp(0.0, 1.0),
            _ => return Err(format!("Unknown wind param: '{}'", id)),
        }
        Ok(())
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "intensity" => Some(self.target_intensity),
            "turbulence" => Some(self.turbulence),
            "whistle_amount" => Some(self.whistle_amount),
            "whistle_freq" => Some(self.whistle_freq),
            "gust_variability" => Some(self.gust_variability),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wind_produces_output() {
        let mut w = Wind::new(44100.0);
        w.note_on(60, 0.5);
        // Warm up past intensity smoothing
        let mut max_val: f32 = 0.0;
        for _ in 0..44100 {
            let s = w.process();
            max_val = max_val.max(s.abs());
        }
        assert!(max_val > 0.001, "Wind should produce audible output");
    }

    #[test]
    fn wind_silent_after_note_off() {
        let mut w = Wind::new(44100.0);
        w.note_on(60, 0.5);
        // Let it run
        for _ in 0..22050 {
            w.process();
        }
        w.note_off(60);
        // After enough samples, should be silent
        let mut last = 0.0f32;
        for _ in 0..88200 {
            last = w.process();
        }
        assert!(last.abs() < 0.001, "Wind should be silent after note_off");
    }

    #[test]
    fn wind_params_roundtrip() {
        let mut w = Wind::new(44100.0);
        w.set_param("turbulence", 0.8).unwrap();
        assert!((w.get_param("turbulence").unwrap() - 0.8).abs() < 1e-6);

        w.set_param("whistle_amount", 0.6).unwrap();
        assert!((w.get_param("whistle_amount").unwrap() - 0.6).abs() < 1e-6);

        w.set_param("whistle_freq", 1200.0).unwrap();
        assert!((w.get_param("whistle_freq").unwrap() - 1200.0).abs() < 1e-6);

        w.set_param("gust_variability", 0.9).unwrap();
        assert!((w.get_param("gust_variability").unwrap() - 0.9).abs() < 1e-6);

        assert!(w.set_param("nonexistent", 0.5).is_err());
    }

    #[test]
    fn wind_ou_gust_stays_bounded() {
        let mut w = Wind::new(44100.0);
        w.gust_variability = 1.0;
        w.note_on(60, 1.0);
        w.smooth_intensity = 1.0;
        for _ in 0..44100 {
            let g = w.ou_step();
            assert!(g >= 0.2 && g <= 2.5, "OU gust out of bounds: {}", g);
        }
    }

    #[test]
    fn wind_default_params_count() {
        let w = Wind::new(44100.0);
        assert_eq!(w.params().len(), 5);
    }
}
