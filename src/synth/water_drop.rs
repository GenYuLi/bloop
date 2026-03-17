use crate::dsp::envelope::ExpDecay;
use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::dsp::noise::NoiseGen;
use crate::dsp::oscillator::PhaseAccumulator;
use crate::synth::instrument::{midi_to_freq, Instrument, ParamDescriptor};

// --- Named constants ---

/// Maximum number of simultaneously active drop voices (stack-allocated)
const MAX_VOICES: usize = 16;

/// Number of inharmonic modal resonances per bubble
const NUM_MODES: usize = 4;

/// Inharmonic mode frequency ratios for a spherical air bubble
/// Derived from higher-order Minnaert resonance modes
const MODE_RATIOS: [f32; NUM_MODES] = [1.0, 1.6, 2.1, 2.8];

/// Relative amplitude of each bubble mode (higher modes are quieter)
const MODE_AMPLITUDES: [f32; NUM_MODES] = [1.0, 0.45, 0.25, 0.12];

/// Decay rate multiplier per mode (higher modes decay faster)
const MODE_DECAY_MULTIPLIERS: [f32; NUM_MODES] = [1.0, 1.8, 2.5, 3.2];

/// Base decay rate for the primary bubble oscillation (Hz)
const BASE_DECAY_RATE: f32 = 25.0;

/// Velocity contribution to decay rate (higher velocity = slower decay)
const VELOCITY_DECAY_SCALE: f32 = 15.0;

/// Frequency chirp: ratio of start frequency to base frequency
const CHIRP_START_RATIO: f32 = 0.7;

/// Minimum drop duration in seconds
const MIN_DURATION: f32 = 0.03;

/// Duration scaling factor based on frequency
const DURATION_FREQ_SCALE: f32 = 0.10;

/// Maximum frequency for duration scaling normalization (Hz)
const DURATION_FREQ_NORM: f32 = 4000.0;

/// Bandpass Q for bubble resonance shaping
const BUBBLE_BANDPASS_Q: f32 = 1.5;

/// Splash highpass filter cutoff frequency (Hz)
const SPLASH_HIGHPASS_FREQ: f32 = 2000.0;

/// Splash highpass filter Q
const SPLASH_HIGHPASS_Q: f32 = 0.707;

/// Splash envelope decay rate (very fast)
const SPLASH_DECAY_RATE: f32 = 500.0;

/// Energy threshold for spawning secondary ripples (fraction of initial)
/// When envelope drops below this, secondary bubbles are triggered
const SECONDARY_SPAWN_THRESHOLD: f32 = 0.5;

/// Number of secondary ripple bubbles spawned after primary decay
const NUM_SECONDARY_RIPPLES: usize = 3;

/// Frequency multipliers for secondary ripple bubbles (relative to base)
const SECONDARY_FREQ_MULTIPLIERS: [f32; NUM_SECONDARY_RIPPLES] = [2.0, 2.5, 3.0];

/// Amplitude multipliers for secondary ripple bubbles (relative to velocity)
const SECONDARY_AMP_MULTIPLIERS: [f32; NUM_SECONDARY_RIPPLES] = [0.12, 0.08, 0.05];

/// LCG multiplier (Numerical Recipes) for bubble size randomization
const LCG_MULTIPLIER: u32 = 1664525;

/// LCG increment (Numerical Recipes)
const LCG_INCREMENT: u32 = 1013904223;

/// Maximum bubble size randomization range (±fraction of base frequency)
const BUBBLE_SIZE_RANDOM_RANGE: f32 = 0.15;

/// Default bubble_size parameter value
const DEFAULT_BUBBLE_SIZE: f32 = 0.5;

/// Default splash_amount parameter value
const DEFAULT_SPLASH_AMOUNT: f32 = 0.4;

/// Default surface_type parameter value (0.0 = water)
const DEFAULT_SURFACE_TYPE: f32 = 0.0;

/// Surface type: water — damping multiplier
const SURFACE_WATER_DAMPING: f32 = 1.0;

/// Surface type: wood — faster damping
const SURFACE_WOOD_DAMPING: f32 = 1.8;

/// Surface type: metal — slower damping, more ring
const SURFACE_METAL_DAMPING: f32 = 0.6;

/// Surface type: wood — mid-frequency emphasis bandpass center (Hz)
const SURFACE_WOOD_MID_FREQ: f32 = 800.0;

/// Surface type: metal — brightness highshelf boost (Hz)
const SURFACE_METAL_BRIGHT_FREQ: f32 = 4000.0;

/// Surface type: water — secondary ripple amplitude scale
const SURFACE_WATER_RIPPLE_SCALE: f32 = 1.0;

/// Surface type: wood — secondary ripple amplitude scale (less ripples)
const SURFACE_WOOD_RIPPLE_SCALE: f32 = 0.4;

/// Surface type: metal — secondary ripple amplitude scale (moderate)
const SURFACE_METAL_RIPPLE_SCALE: f32 = 0.7;

/// Silence threshold for deactivating a voice
const SILENCE_THRESHOLD: f32 = 0.0001;

/// Maximum lifetime multiplier (voice killed after duration * this)
const MAX_LIFETIME_MULT: f32 = 3.0;

// --- Structs ---

/// A single modal resonance within a bubble
#[derive(Clone)]
struct BubbleMode {
    phase: PhaseAccumulator,
    decay: ExpDecay,
    freq_ratio: f32,
    amplitude: f32,
}

/// A single drop voice with multi-modal bubble resonance
struct DropVoice {
    base_freq: f32,
    freq_start: f32,
    freq_end: f32,
    duration: f32,
    time: f32,
    velocity: f32,
    modes: [BubbleMode; NUM_MODES],
    filter: BiquadFilter,
    active: bool,
    /// Whether this drop has spawned its secondary ripples
    spawned_secondary: bool,
    /// Whether this is a secondary ripple (don't spawn more)
    is_secondary: bool,
    /// Splash transient state
    splash_noise: NoiseGen,
    splash_decay: ExpDecay,
    splash_filter: BiquadFilter,
    splash_amount: f32,
}

/// Water drop synthesizer — enhanced multi-modal bubble resonance model.
///
/// Models the Minnaert resonance of an air bubble oscillating when a water
/// drop impacts a surface. Features:
/// - Multi-modal bubble resonance (4 inharmonic modes)
/// - Bubble size randomization for natural variation
/// - Splash transient (highpass-filtered noise burst)
/// - Secondary ripple coupling (smaller bubbles after primary decay)
/// - Surface type parameter (water/wood/metal)
pub struct WaterDrop {
    sample_rate: f32,
    dt: f32,
    /// Active drop voices (fixed-size array, no heap in hot path)
    drops: [Option<DropVoice>; MAX_VOICES],
    /// LCG state for bubble size randomization
    rng_state: u32,

    // --- User parameters ---
    /// Bubble size: 0.0 = small (high freq), 1.0 = large (low freq)
    bubble_size: f32,
    /// Splash amount: 0.0 = no splash, 1.0 = maximum splash transient
    splash_amount: f32,
    /// Surface type: 0.0 = water, 0.5 = wood, 1.0 = metal
    surface_type: f32,
}

// --- Impl ---

impl WaterDrop {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            dt: 1.0 / sample_rate,
            drops: Default::default(),
            rng_state: 12345,
            bubble_size: DEFAULT_BUBBLE_SIZE,
            splash_amount: DEFAULT_SPLASH_AMOUNT,
            surface_type: DEFAULT_SURFACE_TYPE,
        }
    }

    /// Generate a pseudo-random f32 in -1.0..1.0 using LCG
    #[inline]
    fn next_random(&mut self) -> f32 {
        self.rng_state = self.rng_state
            .wrapping_mul(LCG_MULTIPLIER)
            .wrapping_add(LCG_INCREMENT);
        (self.rng_state as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// Compute damping multiplier based on surface_type parameter
    #[inline]
    fn damping_multiplier(&self) -> f32 {
        let s = self.surface_type;
        if s <= 0.5 {
            // Water (0.0) to Wood (0.5)
            let t = s * 2.0;
            SURFACE_WATER_DAMPING + t * (SURFACE_WOOD_DAMPING - SURFACE_WATER_DAMPING)
        } else {
            // Wood (0.5) to Metal (1.0)
            let t = (s - 0.5) * 2.0;
            SURFACE_WOOD_DAMPING + t * (SURFACE_METAL_DAMPING - SURFACE_WOOD_DAMPING)
        }
    }

    /// Compute secondary ripple amplitude scale based on surface_type
    #[inline]
    fn ripple_scale(&self) -> f32 {
        let s = self.surface_type;
        if s <= 0.5 {
            let t = s * 2.0;
            SURFACE_WATER_RIPPLE_SCALE + t * (SURFACE_WOOD_RIPPLE_SCALE - SURFACE_WATER_RIPPLE_SCALE)
        } else {
            let t = (s - 0.5) * 2.0;
            SURFACE_WOOD_RIPPLE_SCALE + t * (SURFACE_METAL_RIPPLE_SCALE - SURFACE_WOOD_RIPPLE_SCALE)
        }
    }

    fn spawn_drop(&mut self, base_freq: f32, velocity: f32, is_secondary: bool) {
        // Apply bubble size: shifts frequency. size=0 → 2× freq, size=1 → 0.5× freq
        let size_factor = 2.0_f32.powf(1.0 - 2.0 * self.bubble_size);
        let mut freq = base_freq * size_factor;

        // Randomize bubble radius slightly (±BUBBLE_SIZE_RANDOM_RANGE)
        if !is_secondary {
            let rand_val = self.next_random();
            freq *= 1.0 + rand_val * BUBBLE_SIZE_RANDOM_RANGE;
        }

        let duration = MIN_DURATION
            + DURATION_FREQ_SCALE * (1.0 - freq / DURATION_FREQ_NORM).max(0.0);
        let freq_start = freq * CHIRP_START_RATIO;
        let freq_end = freq;

        let damping = self.damping_multiplier();
        let base_rate = BASE_DECAY_RATE + VELOCITY_DECAY_SCALE * (1.0 - velocity);
        let adjusted_rate = base_rate * damping;

        // Create multi-modal bubble resonances
        let modes: [BubbleMode; NUM_MODES] = core::array::from_fn(|i| {
            let mut decay = ExpDecay::new(
                adjusted_rate * MODE_DECAY_MULTIPLIERS[i],
                self.sample_rate,
            );
            decay.trigger();
            BubbleMode {
                phase: PhaseAccumulator::new(self.sample_rate),
                decay,
                freq_ratio: MODE_RATIOS[i],
                amplitude: MODE_AMPLITUDES[i],
            }
        });

        // Surface-dependent filter: wood emphasizes mids, metal is brighter
        let filter = if self.surface_type > 0.7 {
            // Metal: wider bandpass at higher freq
            BiquadFilter::new(
                FilterType::BandPass,
                SURFACE_METAL_BRIGHT_FREQ.min(freq * 2.0),
                BUBBLE_BANDPASS_Q * 0.8,
                self.sample_rate,
            )
        } else if self.surface_type > 0.3 {
            // Wood: mid-frequency emphasis
            BiquadFilter::new(
                FilterType::BandPass,
                SURFACE_WOOD_MID_FREQ.min(freq * 1.5),
                BUBBLE_BANDPASS_Q * 1.2,
                self.sample_rate,
            )
        } else {
            // Water: normal bandpass
            BiquadFilter::new(
                FilterType::BandPass,
                freq,
                BUBBLE_BANDPASS_Q,
                self.sample_rate,
            )
        };

        // Splash transient
        let splash_seed = self.rng_state;
        let splash_noise = NoiseGen::new(splash_seed);
        let mut splash_decay = ExpDecay::new(SPLASH_DECAY_RATE, self.sample_rate);
        if !is_secondary {
            splash_decay.trigger();
        }
        let splash_filter = BiquadFilter::new(
            FilterType::HighPass,
            SPLASH_HIGHPASS_FREQ,
            SPLASH_HIGHPASS_Q,
            self.sample_rate,
        );

        let voice = DropVoice {
            base_freq: freq,
            freq_start,
            freq_end,
            duration,
            time: 0.0,
            velocity,
            modes,
            filter,
            active: true,
            spawned_secondary: is_secondary, // secondary drops don't spawn more
            is_secondary,
            splash_noise,
            splash_decay,
            splash_filter,
            splash_amount: self.splash_amount,
        };

        // Find an empty slot
        for slot in &mut self.drops {
            if slot.is_none() {
                *slot = Some(voice);
                return;
            }
        }
        // If all slots full, overwrite the oldest (first active)
        self.drops[0] = Some(voice);
    }
}

impl Instrument for WaterDrop {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let freq = midi_to_freq(note);
        self.spawn_drop(freq, velocity, false);
    }

    fn note_off(&mut self, _note: u8) {
        // Water drops decay naturally, no explicit release needed
    }

    fn process(&mut self) -> f32 {
        let dt = self.dt;
        let mut out = 0.0;

        // Collect secondary ripple spawn requests (no heap alloc)
        let mut secondary_requests: [(f32, f32); MAX_VOICES] = [(0.0, 0.0); MAX_VOICES];
        let mut secondary_count: usize = 0;
        let ripple_scale = self.ripple_scale();

        for slot in &mut self.drops {
            let drop = match slot.as_mut() {
                Some(d) if d.active => d,
                _ => continue,
            };

            let t = drop.time;
            if t > drop.duration * MAX_LIFETIME_MULT {
                drop.active = false;
                *slot = None;
                continue;
            }

            // Check if all modes are finished
            let any_mode_active = drop.modes.iter().any(|m| m.decay.is_active());
            let splash_active = drop.splash_decay.is_active();
            if !any_mode_active && !splash_active {
                drop.active = false;
                *slot = None;
                continue;
            }

            // --- Splash transient ---
            let mut splash_sample = 0.0;
            if splash_active {
                let noise = drop.splash_noise.white();
                let env = drop.splash_decay.next_sample();
                splash_sample = drop.splash_filter.process(noise * env * drop.splash_amount);
            }

            // --- Multi-modal bubble resonance ---
            let progress = (t / drop.duration).min(1.0);
            let base_freq =
                drop.freq_start + (drop.freq_end - drop.freq_start) * progress * progress;

            let mut bubble_sample = 0.0;
            for mode in &mut drop.modes {
                if !mode.decay.is_active() {
                    continue;
                }
                let mode_freq = base_freq * mode.freq_ratio;
                let signal = mode.phase.tick(mode_freq);
                let env = mode.decay.next_sample();
                bubble_sample += signal * env * mode.amplitude;
            }
            bubble_sample *= drop.velocity;

            // Apply bandpass filter for realistic resonance shaping
            let filtered = drop.filter.process(bubble_sample);

            // --- Check for secondary ripple spawning ---
            if !drop.spawned_secondary && !drop.is_secondary {
                // Check if primary mode envelope has decayed past threshold
                let primary_env_level = if drop.modes[0].decay.is_active() {
                    // Approximate: exp(-rate * t)
                    let rate = drop.modes[0].decay.decay_rate;
                    (-rate * t).exp()
                } else {
                    0.0
                };
                if primary_env_level < SECONDARY_SPAWN_THRESHOLD && t > 0.005 {
                    drop.spawned_secondary = true;
                    // ripple_scale computed before loop to avoid borrow conflict
                    for i in 0..NUM_SECONDARY_RIPPLES {
                        if secondary_count < MAX_VOICES {
                            secondary_requests[secondary_count] = (
                                drop.base_freq * SECONDARY_FREQ_MULTIPLIERS[i],
                                drop.velocity * SECONDARY_AMP_MULTIPLIERS[i] * ripple_scale,
                            );
                            secondary_count += 1;
                        }
                    }
                }
            }

            out += filtered + splash_sample;
            drop.time += dt;
        }

        // Spawn secondary ripples (outside the borrow of self.drops)
        for i in 0..secondary_count {
            let (freq, amp) = secondary_requests[i];
            if amp > SILENCE_THRESHOLD {
                self.spawn_drop(freq, amp, true);
            }
        }

        out
    }

    fn name(&self) -> &str {
        "Water Drop"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.dt = 1.0 / rate;
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "bubble_size",
                name: "Bubble Size",
                min: 0.0,
                max: 1.0,
                default: DEFAULT_BUBBLE_SIZE,
                value: self.bubble_size,
                unit: "",
                step: 0.01,
            },
            ParamDescriptor {
                id: "splash_amount",
                name: "Splash Amount",
                min: 0.0,
                max: 1.0,
                default: DEFAULT_SPLASH_AMOUNT,
                value: self.splash_amount,
                unit: "",
                step: 0.01,
            },
            ParamDescriptor {
                id: "surface_type",
                name: "Surface Type",
                min: 0.0,
                max: 1.0,
                default: DEFAULT_SURFACE_TYPE,
                value: self.surface_type,
                unit: "",
                step: 0.01,
            },
        ]
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            "bubble_size" => self.bubble_size = value.clamp(0.0, 1.0),
            "splash_amount" => self.splash_amount = value.clamp(0.0, 1.0),
            "surface_type" => self.surface_type = value.clamp(0.0, 1.0),
            _ => return Err(format!("Unknown parameter: {id}")),
        }
        Ok(())
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "bubble_size" => Some(self.bubble_size),
            "splash_amount" => Some(self.splash_amount),
            "surface_type" => Some(self.surface_type),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_water_drop_produces_output() {
        let mut wd = WaterDrop::new(44100.0);
        wd.note_on(60, 0.8); // C4
        let mut max_sample = 0.0f32;
        for _ in 0..4410 {
            // 100ms
            let s = wd.process();
            max_sample = max_sample.max(s.abs());
        }
        assert!(
            max_sample > 0.001,
            "WaterDrop should produce audible output, got {max_sample}"
        );
    }

    #[test]
    fn test_water_drop_decays_to_silence() {
        let mut wd = WaterDrop::new(44100.0);
        wd.note_on(72, 0.5); // C5
        // Process 2 seconds — should have decayed by then
        for _ in 0..88200 {
            wd.process();
        }
        let mut max_tail = 0.0f32;
        for _ in 0..4410 {
            max_tail = max_tail.max(wd.process().abs());
        }
        assert!(
            max_tail < 0.001,
            "WaterDrop should decay to silence, got {max_tail}"
        );
    }

    #[test]
    fn test_params_roundtrip() {
        let mut wd = WaterDrop::new(44100.0);
        assert_eq!(wd.get_param("bubble_size"), Some(DEFAULT_BUBBLE_SIZE));
        wd.set_param("bubble_size", 0.8).unwrap();
        assert_eq!(wd.get_param("bubble_size"), Some(0.8));

        wd.set_param("splash_amount", 0.0).unwrap();
        assert_eq!(wd.get_param("splash_amount"), Some(0.0));

        wd.set_param("surface_type", 1.0).unwrap();
        assert_eq!(wd.get_param("surface_type"), Some(1.0));

        assert!(wd.set_param("nonexistent", 0.5).is_err());
        assert_eq!(wd.get_param("nonexistent"), None);
    }

    #[test]
    fn test_surface_types_produce_different_output() {
        let note = 60;
        let vel = 0.7;
        let samples = 2205; // 50ms

        let mut outputs = [0.0f32; 3];
        for (i, surface) in [0.0, 0.5, 1.0].iter().enumerate() {
            let mut wd = WaterDrop::new(44100.0);
            wd.set_param("surface_type", *surface).unwrap();
            wd.note_on(note, vel);
            let mut energy = 0.0f32;
            for _ in 0..samples {
                let s = wd.process();
                energy += s * s;
            }
            outputs[i] = energy;
        }
        // Different surfaces should produce measurably different energy
        assert!(
            (outputs[0] - outputs[1]).abs() > 1e-6
                || (outputs[1] - outputs[2]).abs() > 1e-6,
            "Surface types should produce different output: {outputs:?}"
        );
    }

    #[test]
    fn test_multi_modal_modes() {
        let mut wd = WaterDrop::new(44100.0);
        wd.set_param("splash_amount", 0.0).unwrap(); // disable splash for clean test
        wd.note_on(60, 0.8);

        // Collect output — multi-modal should have richer spectrum than single mode
        let mut samples = Vec::with_capacity(4410);
        for _ in 0..4410 {
            samples.push(wd.process());
        }

        // Verify we have some signal
        let rms: f32 = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
        assert!(rms > 0.0001, "Multi-modal output should have measurable RMS");
    }

    #[test]
    fn test_bubble_size_affects_frequency() {
        let samples = 4410; // 100ms

        // Small bubbles (size=0.0) → higher frequency → more zero crossings
        let mut wd_small = WaterDrop::new(44100.0);
        wd_small.set_param("bubble_size", 0.0).unwrap();
        wd_small.set_param("splash_amount", 0.0).unwrap();
        wd_small.note_on(60, 0.8);

        let mut crossings_small = 0u32;
        let mut prev = 0.0f32;
        for _ in 0..samples {
            let s = wd_small.process();
            if s * prev < 0.0 {
                crossings_small += 1;
            }
            prev = s;
        }

        // Large bubbles (size=1.0) → lower frequency → fewer zero crossings
        let mut wd_large = WaterDrop::new(44100.0);
        wd_large.set_param("bubble_size", 1.0).unwrap();
        wd_large.set_param("splash_amount", 0.0).unwrap();
        wd_large.note_on(60, 0.8);

        let mut crossings_large = 0u32;
        prev = 0.0;
        for _ in 0..samples {
            let s = wd_large.process();
            if s * prev < 0.0 {
                crossings_large += 1;
            }
            prev = s;
        }

        assert!(
            crossings_small > crossings_large,
            "Small bubbles should have more zero crossings ({crossings_small}) \
             than large bubbles ({crossings_large})"
        );
    }
}
