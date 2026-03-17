use std::f32::consts::PI;

use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::noise::{NoiseGen, PinkNoise};
use crate::dsp::oscillator::PhaseAccumulator;
use crate::synth::instrument::{Instrument, ParamDescriptor};

// ── Named constants ──────────────────────────────────────────────────────────

/// Number of leaf flutter modal resonators (thin-plate vibration modes)
const NUM_LEAF_MODES: usize = 4;

/// Number of trunk/branch low-frequency modal resonators
const NUM_TRUNK_MODES: usize = 2;

/// Minimum leaf rustle burst duration in seconds (~2ms)
const RUSTLE_BURST_MIN_S: f32 = 0.002;

/// Maximum leaf rustle burst duration in seconds (~5ms)
const RUSTLE_BURST_MAX_S: f32 = 0.005;

/// Rustle bandpass filter center frequencies (Hz) — leaf collision transients
const RUSTLE_BP_FREQ_LO: f32 = 1500.0;
const RUSTLE_BP_FREQ_HI: f32 = 4500.0;

/// Rustle bandpass Q factor
const RUSTLE_BP_Q: f32 = 2.0;

// ── Leaf flutter mode frequencies per vegetation type (Hz) ───────────────────
// Thin-plate vibration modes: higher frequencies for smaller/thinner leaves

/// Grass: high-freq flutter dominant (2-5 kHz range)
const GRASS_FLUTTER_FREQS: [f32; NUM_LEAF_MODES] = [2200.0, 3100.0, 3800.0, 4600.0];
/// Grass flutter Q values
const GRASS_FLUTTER_Q: [f32; NUM_LEAF_MODES] = [4.0, 5.0, 3.5, 4.5];

/// Leaves/Bush: mid-freq flutter (1-3 kHz range)
const LEAVES_FLUTTER_FREQS: [f32; NUM_LEAF_MODES] = [1000.0, 1600.0, 2300.0, 2800.0];
/// Leaves flutter Q values
const LEAVES_FLUTTER_Q: [f32; NUM_LEAF_MODES] = [5.0, 4.0, 6.0, 3.5];

/// BigTree: broad leaf spectrum, lower modes
const BIGTREE_FLUTTER_FREQS: [f32; NUM_LEAF_MODES] = [800.0, 1400.0, 2200.0, 3200.0];
/// BigTree flutter Q values
const BIGTREE_FLUTTER_Q: [f32; NUM_LEAF_MODES] = [6.0, 5.0, 4.0, 3.0];

/// Banyan: dense canopy, spread modes
const BANYAN_FLUTTER_FREQS: [f32; NUM_LEAF_MODES] = [900.0, 1500.0, 2400.0, 3600.0];
/// Banyan flutter Q values
const BANYAN_FLUTTER_Q: [f32; NUM_LEAF_MODES] = [5.0, 6.0, 4.5, 3.5];

// ── Trunk/branch resonance frequencies (Hz) ─────────────────────────────────
// Only meaningful for BigTree and Banyan

/// BigTree trunk modes: deep swaying resonance
const BIGTREE_TRUNK_FREQS: [f32; NUM_TRUNK_MODES] = [65.0, 140.0];
/// BigTree trunk Q values
const BIGTREE_TRUNK_Q: [f32; NUM_TRUNK_MODES] = [8.0, 6.0];

/// Banyan trunk modes: slightly higher due to multiple trunks/roots
const BANYAN_TRUNK_FREQS: [f32; NUM_TRUNK_MODES] = [80.0, 170.0];
/// Banyan trunk Q values
const BANYAN_TRUNK_Q: [f32; NUM_TRUNK_MODES] = [7.0, 5.0];

// ── Aeolian whistle (Banyan aerial roots) ────────────────────────────────────

/// Number of Banyan aeolian whistle oscillators
const NUM_WHISTLES: usize = 3;

/// Aeolian tone base frequencies (Hz) — whistling through aerial roots
const BANYAN_WHISTLE_FREQS: [f32; NUM_WHISTLES] = [780.0, 1150.0, 1620.0];

/// Enhanced whistle gains for upgraded Banyan aeolian tones (strengthened from [0.05, 0.03, 0.02])
const BANYAN_WHISTLE_ENHANCED_GAINS: [f32; NUM_WHISTLES] = [0.08, 0.05, 0.04];

/// Whistle onset threshold (intensity must exceed this for whistling)
const WHISTLE_ONSET_THRESHOLD: f32 = 0.3;

// ── Gust envelope ────────────────────────────────────────────────────────────

/// Gust modulation depth: output varies between (1-depth) and 1.0
const GUST_DEPTH: f32 = 0.3;

/// Gust base level
const GUST_BASE: f32 = 0.7;

/// Minimum gust cycle speed (Hz)
const GUST_SPEED_MIN: f32 = 0.05;

/// Range of random gust speed variation (Hz)
const GUST_SPEED_RANGE: f32 = 0.2;

// ── Flutter modulation rates (Hz) ───────────────────────────────────────────

/// Grass: many small blades, fast flutter
const FLUTTER_RATE_GRASS: f32 = 20.0;
/// Leaves: medium flutter
const FLUTTER_RATE_LEAVES: f32 = 8.0;
/// BigTree: slow, heavy branches
const FLUTTER_RATE_BIGTREE: f32 = 3.0;
/// Banyan: dense canopy, moderate flutter
const FLUTTER_RATE_BANYAN: f32 = 12.0;

/// Flutter smoothing coefficient (exponential approach)
const FLUTTER_SMOOTH: f32 = 0.01;
/// Flutter minimum amplitude
const FLUTTER_MIN: f32 = 0.3;
/// Flutter random amplitude range
const FLUTTER_RANGE: f32 = 0.7;

// ── Rustle trigger rates per type (probability per sample at intensity=1.0) ──

/// Grass: fast rustle rate
const RUSTLE_RATE_GRASS: f32 = 0.0008;
/// Leaves: light rustle
const RUSTLE_RATE_LEAVES: f32 = 0.0004;
/// BigTree: slower rustle
const RUSTLE_RATE_BIGTREE: f32 = 0.0002;
/// Banyan: moderate rustle
const RUSTLE_RATE_BANYAN: f32 = 0.0005;

// ── Wind speed → higher mode excitation scaling ─────────────────────────────

/// At max intensity, the highest leaf flutter mode gets this gain multiplier
const WIND_SPEED_HI_MODE_BOOST: f32 = 2.0;

// ── Param IDs ────────────────────────────────────────────────────────────────

const PARAM_LEAF_DENSITY: &str = "leaf_density";
const PARAM_TRUNK_RESONANCE: &str = "trunk_resonance";
const PARAM_FLUTTER_RATE: &str = "flutter_rate";

// ═════════════════════════════════════════════════════════════════════════════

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

/// Leaf rustle burst state — short collision transient
struct RustleBurst {
    /// Remaining samples in current burst
    remaining: u32,
    /// Total duration of current burst in samples
    duration: u32,
}

/// Wind-through-vegetation synthesizer.
///
/// Physically models how wind interacts with different plant structures:
/// - Each type has a characteristic frequency range and modulation pattern
/// - Intensity controls wind speed (affects volume and spectral brightness)
/// - Random flutter events simulate individual leaves/branches catching gusts
/// - Leaf flutter modal resonators simulate thin-plate vibration modes
/// - Trunk/branch resonance adds low-frequency swaying (BigTree, Banyan only)
/// - Stochastic leaf rustle bursts simulate leaf-to-leaf collisions
pub struct Vegetation {
    sample_rate: f32,
    dt: f32,
    veg_type: VegetationType,
    intensity: f32,

    // Noise sources
    pink: PinkNoise,
    white_rng: NoiseGen,

    // Main spectral shaping (original broadband filters)
    filter_lo: BiquadFilter,
    filter_mid: BiquadFilter,
    filter_hi: BiquadFilter,

    // Leaf flutter modal resonators (thin-plate vibration modes, 800-4000 Hz)
    leaf_flutter_modes: [BiquadFilter; NUM_LEAF_MODES],
    /// Per-mode base gain (set by vegetation type)
    leaf_flutter_gains: [f32; NUM_LEAF_MODES],

    // Trunk/branch low-frequency modal resonators (50-200 Hz)
    trunk_modes: [BiquadFilter; NUM_TRUNK_MODES],
    /// Per-mode base gain
    trunk_gains: [f32; NUM_TRUNK_MODES],

    // Leaf rustle (collision transients)
    rustle_rng: NoiseGen,
    rustle_burst: RustleBurst,
    rustle_bp_lo: BiquadFilter,
    rustle_bp_hi: BiquadFilter,
    /// Base trigger rate (per-sample probability at intensity=1.0)
    rustle_base_rate: f32,

    // Flutter modulation (random leaf/branch catches)
    flutter_rng: NoiseGen,
    flutter_phase: f32,
    flutter_target: f32,
    flutter_current: f32,
    /// Base flutter rate for this type (Hz)
    flutter_base_rate: f32,

    // For Banyan: aerial root whistling
    whistle_phases: [PhaseAccumulator; NUM_WHISTLES],
    whistle_freqs: [f32; NUM_WHISTLES],

    // Gust envelope
    gust_phase: f32,
    gust_speed: f32,

    // ── User-adjustable parameters ──
    /// Controls rustle amount (0.0-1.0)
    leaf_density: f32,
    /// Trunk/branch modal mix (0.0-1.0)
    trunk_resonance: f32,
    /// Leaf flutter speed multiplier (0.0-1.0)
    flutter_rate_param: f32,
}

impl Vegetation {
    pub fn new(veg_type: VegetationType, sample_rate: f32) -> Self {
        let (lo_freq, lo_q, mid_freq, mid_q, hi_freq, hi_q) = match veg_type {
            VegetationType::Grass => (2000.0, 0.5, 5000.0, 1.0, 8000.0, 0.7),
            VegetationType::Leaves => (500.0, 0.4, 2000.0, 0.8, 5000.0, 0.5),
            VegetationType::BigTree => (100.0, 0.3, 300.0, 0.5, 1000.0, 0.4),
            VegetationType::Banyan => (200.0, 0.4, 1000.0, 0.7, 4000.0, 0.6),
        };

        // Select leaf flutter mode parameters by type
        let (flutter_freqs, flutter_qs) = match veg_type {
            VegetationType::Grass => (GRASS_FLUTTER_FREQS, GRASS_FLUTTER_Q),
            VegetationType::Leaves => (LEAVES_FLUTTER_FREQS, LEAVES_FLUTTER_Q),
            VegetationType::BigTree => (BIGTREE_FLUTTER_FREQS, BIGTREE_FLUTTER_Q),
            VegetationType::Banyan => (BANYAN_FLUTTER_FREQS, BANYAN_FLUTTER_Q),
        };

        // Build leaf flutter modal resonators
        let leaf_flutter_modes = std::array::from_fn(|i| {
            BiquadFilter::new(FilterType::BandPass, flutter_freqs[i], flutter_qs[i], sample_rate)
        });

        // Per-mode gains: lower modes louder, type-dependent overall level
        let leaf_flutter_base = match veg_type {
            VegetationType::Grass => 0.25,
            VegetationType::Leaves => 0.20,
            VegetationType::BigTree => 0.12,
            VegetationType::Banyan => 0.18,
        };
        let leaf_flutter_gains = [
            leaf_flutter_base * 1.0,
            leaf_flutter_base * 0.8,
            leaf_flutter_base * 0.6,
            leaf_flutter_base * 0.4,
        ];

        // Build trunk/branch resonators (only meaningful for BigTree/Banyan)
        let (trunk_freqs, trunk_qs) = match veg_type {
            VegetationType::BigTree => (BIGTREE_TRUNK_FREQS, BIGTREE_TRUNK_Q),
            VegetationType::Banyan => (BANYAN_TRUNK_FREQS, BANYAN_TRUNK_Q),
            // Grass/Leaves get dummy values (gains will be 0)
            _ => ([100.0, 180.0], [5.0, 5.0]),
        };
        let trunk_modes = std::array::from_fn(|i| {
            BiquadFilter::new(FilterType::BandPass, trunk_freqs[i], trunk_qs[i], sample_rate)
        });
        let trunk_gains = match veg_type {
            VegetationType::BigTree => [0.35, 0.20],
            VegetationType::Banyan => [0.25, 0.15],
            _ => [0.0, 0.0], // No trunk resonance for Grass/Leaves
        };

        // Default trunk_resonance param depends on type
        let trunk_resonance_default = match veg_type {
            VegetationType::BigTree => 0.7,
            VegetationType::Banyan => 0.5,
            _ => 0.0,
        };

        // Flutter base rate
        let flutter_base_rate = match veg_type {
            VegetationType::Grass => FLUTTER_RATE_GRASS,
            VegetationType::Leaves => FLUTTER_RATE_LEAVES,
            VegetationType::BigTree => FLUTTER_RATE_BIGTREE,
            VegetationType::Banyan => FLUTTER_RATE_BANYAN,
        };

        // Rustle base rate
        let rustle_base_rate = match veg_type {
            VegetationType::Grass => RUSTLE_RATE_GRASS,
            VegetationType::Leaves => RUSTLE_RATE_LEAVES,
            VegetationType::BigTree => RUSTLE_RATE_BIGTREE,
            VegetationType::Banyan => RUSTLE_RATE_BANYAN,
        };

        Self {
            sample_rate,
            dt: 1.0 / sample_rate,
            veg_type,
            intensity: 0.0,
            pink: PinkNoise::new(200),
            white_rng: NoiseGen::new(201),
            filter_lo: BiquadFilter::new(FilterType::BandPass, lo_freq, lo_q, sample_rate),
            filter_mid: BiquadFilter::new(FilterType::BandPass, mid_freq, mid_q, sample_rate),
            filter_hi: BiquadFilter::new(FilterType::BandPass, hi_freq, hi_q, sample_rate),
            leaf_flutter_modes,
            leaf_flutter_gains,
            trunk_modes,
            trunk_gains,
            rustle_rng: NoiseGen::new(203),
            rustle_burst: RustleBurst {
                remaining: 0,
                duration: 0,
            },
            rustle_bp_lo: BiquadFilter::new(
                FilterType::BandPass,
                RUSTLE_BP_FREQ_LO,
                RUSTLE_BP_Q,
                sample_rate,
            ),
            rustle_bp_hi: BiquadFilter::new(
                FilterType::BandPass,
                RUSTLE_BP_FREQ_HI,
                RUSTLE_BP_Q,
                sample_rate,
            ),
            rustle_base_rate,
            flutter_rng: NoiseGen::new(202),
            flutter_phase: 0.0,
            flutter_target: 0.5,
            flutter_current: 0.5,
            flutter_base_rate,
            whistle_phases: [PhaseAccumulator::new(sample_rate); NUM_WHISTLES],
            whistle_freqs: BANYAN_WHISTLE_FREQS,
            gust_phase: 0.0,
            gust_speed: 0.1,
            // User params
            leaf_density: 0.5,
            trunk_resonance: trunk_resonance_default,
            flutter_rate_param: 0.5,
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

    // ── Private helpers ─────────────────────────────────────────────────────

    /// Compute the effective flutter modulation rate, scaled by flutter_rate_param.
    #[inline]
    fn effective_flutter_rate(&self) -> f32 {
        // flutter_rate_param 0.0 → 0.2× base, 0.5 → 1.0× base, 1.0 → 2.0× base
        let scale = 0.2 + self.flutter_rate_param * 1.8;
        self.flutter_base_rate * scale
    }

    /// Compute wind-speed-dependent per-mode gain multiplier.
    /// Higher modes get more energy at higher wind speeds (intensity).
    #[inline]
    fn wind_speed_mode_gain(&self, mode_index: usize) -> f32 {
        // mode 0: always 1.0; mode N: up to WIND_SPEED_HI_MODE_BOOST at intensity=1.0
        let frac = mode_index as f32 / (NUM_LEAF_MODES - 1) as f32;
        1.0 + frac * (WIND_SPEED_HI_MODE_BOOST - 1.0) * self.intensity
    }

    /// Try to trigger a new rustle burst stochastically.
    #[inline]
    fn maybe_trigger_rustle(&mut self) {
        if self.rustle_burst.remaining > 0 {
            return; // Already bursting
        }
        // Probability scales with intensity and leaf_density
        let prob = self.rustle_base_rate * self.intensity * self.leaf_density * 2.0;
        let rand_val = self.rustle_rng.white().abs();
        if rand_val < prob {
            // Random burst duration between RUSTLE_BURST_MIN_S and RUSTLE_BURST_MAX_S
            let t = RUSTLE_BURST_MIN_S
                + self.rustle_rng.white().abs() * (RUSTLE_BURST_MAX_S - RUSTLE_BURST_MIN_S);
            let dur = (t * self.sample_rate) as u32;
            self.rustle_burst.duration = dur.max(1);
            self.rustle_burst.remaining = dur.max(1);
        }
    }

    /// Generate one sample of leaf rustle burst (bandpass-filtered noise transient).
    #[inline]
    fn process_rustle(&mut self) -> f32 {
        if self.rustle_burst.remaining == 0 {
            return 0.0;
        }
        self.rustle_burst.remaining -= 1;

        // Envelope: triangular window for natural attack/decay
        let progress = 1.0
            - (self.rustle_burst.remaining as f32 / self.rustle_burst.duration as f32);
        let env = if progress < 0.3 {
            progress / 0.3 // Attack
        } else {
            (1.0 - progress) / 0.7 // Decay
        };

        let noise = self.rustle_rng.white();
        let bp_lo = self.rustle_bp_lo.process(noise);
        let bp_hi = self.rustle_bp_hi.process(noise);
        (bp_lo + bp_hi * 0.6) * env * 0.15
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

        let dt = self.dt;

        // --- Gust modulation (slow, organic) ---
        self.gust_phase += 2.0 * PI * self.gust_speed * dt;
        if self.gust_phase > 2.0 * PI {
            self.gust_phase -= 2.0 * PI;
            // Randomize next gust speed
            self.gust_speed =
                GUST_SPEED_MIN + self.flutter_rng.white().abs() * GUST_SPEED_RANGE;
        }
        let gust = GUST_BASE + GUST_DEPTH * self.gust_phase.sin();

        // --- Flutter modulation (rapid, random leaf catches) ---
        let flutter_rate = self.effective_flutter_rate();

        self.flutter_phase += flutter_rate * dt;
        if self.flutter_phase >= 1.0 {
            self.flutter_phase = 0.0;
            self.flutter_target =
                FLUTTER_MIN + self.flutter_rng.white().abs() * FLUTTER_RANGE;
        }
        // Smooth towards target
        self.flutter_current +=
            (self.flutter_target - self.flutter_current) * FLUTTER_SMOOTH;

        // --- Base noise ---
        let pink = self.pink.next_sample();
        let white = self.white_rng.white();

        // Mix ratio depends on vegetation type (original broadband shaping)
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

        // --- Leaf flutter modal resonances ---
        // Noise excites thin-plate vibration modes; intensity boosts higher modes
        let mut flutter_sum = 0.0_f32;
        for i in 0..NUM_LEAF_MODES {
            let mode_out = self.leaf_flutter_modes[i].process(noise);
            let wind_gain = self.wind_speed_mode_gain(i);
            flutter_sum += mode_out * self.leaf_flutter_gains[i] * wind_gain;
        }
        out += flutter_sum * self.flutter_current * gust * self.intensity;

        // --- Trunk/branch resonance (BigTree and Banyan only) ---
        if self.trunk_resonance > 0.0 {
            let mut trunk_sum = 0.0_f32;
            for i in 0..NUM_TRUNK_MODES {
                let mode_out = self.trunk_modes[i].process(noise);
                trunk_sum += mode_out * self.trunk_gains[i];
            }
            out += trunk_sum * self.trunk_resonance * gust * self.intensity;
        }

        // --- Leaf rustle (collision transients) ---
        self.maybe_trigger_rustle();
        out += self.process_rustle() * self.intensity;

        // --- Banyan-specific: aerial root whistling (enhanced) ---
        if self.veg_type == VegetationType::Banyan
            && self.intensity > WHISTLE_ONSET_THRESHOLD
        {
            let whistle_strength =
                (self.intensity - WHISTLE_ONSET_THRESHOLD) / (1.0 - WHISTLE_ONSET_THRESHOLD);
            let mut whistle = 0.0_f32;

            for i in 0..NUM_WHISTLES {
                // Aeolian tone: frequency proportional to wind speed
                let freq = self.whistle_freqs[i] * (0.5 + self.intensity);
                whistle += self.whistle_phases[i].tick(freq)
                    * BANYAN_WHISTLE_ENHANCED_GAINS[i];
            }

            // Whistle is intermittent — modulated by flutter
            out += whistle * whistle_strength * self.flutter_current * gust;
        }

        out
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
        self.dt = 1.0 / rate;
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        let trunk_default = match self.veg_type {
            VegetationType::BigTree => 0.7,
            VegetationType::Banyan => 0.5,
            _ => 0.0,
        };
        vec![
            ParamDescriptor {
                id: PARAM_LEAF_DENSITY,
                name: "Leaf Density",
                min: 0.0,
                max: 1.0,
                default: 0.5,
                value: self.leaf_density,
                unit: "",
                step: 0.05,
            },
            ParamDescriptor {
                id: PARAM_TRUNK_RESONANCE,
                name: "Trunk Resonance",
                min: 0.0,
                max: 1.0,
                default: trunk_default,
                value: self.trunk_resonance,
                unit: "",
                step: 0.05,
            },
            ParamDescriptor {
                id: PARAM_FLUTTER_RATE,
                name: "Flutter Rate",
                min: 0.0,
                max: 1.0,
                default: 0.5,
                value: self.flutter_rate_param,
                unit: "",
                step: 0.05,
            },
        ]
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            PARAM_LEAF_DENSITY => {
                self.leaf_density = value.clamp(0.0, 1.0);
                Ok(())
            }
            PARAM_TRUNK_RESONANCE => {
                self.trunk_resonance = value.clamp(0.0, 1.0);
                Ok(())
            }
            PARAM_FLUTTER_RATE => {
                self.flutter_rate_param = value.clamp(0.0, 1.0);
                Ok(())
            }
            _ => Err(format!("Unknown param: {id}")),
        }
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            PARAM_LEAF_DENSITY => Some(self.leaf_density),
            PARAM_TRUNK_RESONANCE => Some(self.trunk_resonance),
            PARAM_FLUTTER_RATE => Some(self.flutter_rate_param),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_SR: f32 = 44100.0;

    #[test]
    fn test_silence_when_no_note() {
        let mut veg = Vegetation::grass(TEST_SR);
        for _ in 0..100 {
            assert_eq!(veg.process(), 0.0);
        }
    }

    #[test]
    fn test_produces_sound_on_note_on() {
        let mut veg = Vegetation::grass(TEST_SR);
        veg.note_on(60, 0.8);
        let mut max_abs = 0.0_f32;
        for _ in 0..4410 {
            max_abs = max_abs.max(veg.process().abs());
        }
        assert!(max_abs > 0.001, "Expected audible output, got {max_abs}");
    }

    #[test]
    fn test_all_types_produce_sound() {
        for veg_type in [
            VegetationType::Grass,
            VegetationType::Leaves,
            VegetationType::BigTree,
            VegetationType::Banyan,
        ] {
            let mut veg = Vegetation::new(veg_type, TEST_SR);
            veg.note_on(60, 0.8);
            let mut max_abs = 0.0_f32;
            for _ in 0..4410 {
                max_abs = max_abs.max(veg.process().abs());
            }
            assert!(
                max_abs > 0.001,
                "{:?} should produce sound, got {max_abs}",
                veg_type
            );
        }
    }

    #[test]
    fn test_params_roundtrip() {
        let mut veg = Vegetation::big_tree(TEST_SR);
        assert_eq!(veg.get_param(PARAM_LEAF_DENSITY), Some(0.5));
        veg.set_param(PARAM_LEAF_DENSITY, 0.8).unwrap();
        assert_eq!(veg.get_param(PARAM_LEAF_DENSITY), Some(0.8));

        veg.set_param(PARAM_TRUNK_RESONANCE, 0.3).unwrap();
        assert_eq!(veg.get_param(PARAM_TRUNK_RESONANCE), Some(0.3));

        veg.set_param(PARAM_FLUTTER_RATE, 1.0).unwrap();
        assert_eq!(veg.get_param(PARAM_FLUTTER_RATE), Some(1.0));

        assert!(veg.set_param("bogus", 0.5).is_err());
        assert_eq!(veg.get_param("bogus"), None);
    }

    #[test]
    fn test_trunk_resonance_zero_for_grass() {
        let veg = Vegetation::grass(TEST_SR);
        assert_eq!(veg.get_param(PARAM_TRUNK_RESONANCE), Some(0.0));
    }

    #[test]
    fn test_trunk_resonance_nonzero_for_bigtree() {
        let veg = Vegetation::big_tree(TEST_SR);
        let val = veg.get_param(PARAM_TRUNK_RESONANCE).unwrap();
        assert!(val > 0.0, "BigTree should have nonzero trunk resonance default");
    }

    #[test]
    fn test_param_descriptors_count() {
        let veg = Vegetation::banyan(TEST_SR);
        let params = veg.params();
        assert_eq!(params.len(), 3);
    }

    #[test]
    fn test_note_off_silences() {
        let mut veg = Vegetation::leaves(TEST_SR);
        veg.note_on(60, 0.8);
        // Process a few samples
        for _ in 0..100 {
            veg.process();
        }
        veg.note_off(60);
        // After note_off, should be silent
        for _ in 0..10 {
            assert_eq!(veg.process(), 0.0);
        }
    }
}
