use std::f32::consts::PI;

use crate::dsp::envelope::ExpDecay;
use crate::dsp::filter::BiquadFilter;
use crate::dsp::filter::FilterType;
use crate::synth::instrument::{midi_to_freq, Instrument};

/// Water drop synthesizer — enhanced version of the original bloop.
///
/// Models the Minnaert resonance of an air bubble oscillating
/// when a water drop impacts a surface. Now includes a secondary
/// ripple effect that naturally follows the primary impact.
pub struct WaterDrop {
    sample_rate: f32,
    // Active drops
    drops: Vec<DropVoice>,
}

struct DropVoice {
    freq_start: f32,
    freq_end: f32,
    duration: f32,
    time: f32,
    amplitude: f32,
    phase: f32,
    decay: ExpDecay,
    filter: BiquadFilter,
    active: bool,
    /// Whether this drop has spawned its secondary ripple
    spawned_secondary: bool,
    /// Time at which to spawn secondary ripple
    secondary_time: f32,
    /// Parameters for the secondary ripple
    secondary_freq: f32,
    secondary_amp: f32,
}

impl WaterDrop {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            drops: Vec::new(),
        }
    }

    fn spawn_drop(&mut self, base_freq: f32, velocity: f32) {
        self.spawn_drop_inner(base_freq, velocity, true);
    }

    fn spawn_drop_inner(&mut self, base_freq: f32, velocity: f32, with_secondary: bool) {
        let duration = 0.05 + 0.15 * (1.0 - base_freq / 4000.0).max(0.0);
        let freq_start = base_freq * 0.6;
        let freq_end = base_freq;

        let mut decay = ExpDecay::new(15.0 + 10.0 * (1.0 - velocity), self.sample_rate);
        decay.trigger();

        let filter = BiquadFilter::new(
            FilterType::BandPass,
            base_freq,
            3.0,  // Reduced Q for a more natural, less ringy resonance
            self.sample_rate,
        );

        self.drops.push(DropVoice {
            freq_start,
            freq_end,
            duration,
            time: 0.0,
            amplitude: velocity,
            phase: 0.0,
            decay,
            filter,
            active: true,
            spawned_secondary: !with_secondary,
            // Secondary ripple arrives 40-80ms after primary (bounce-back)
            secondary_time: duration * 0.8 + 0.04,
            secondary_freq: base_freq * 1.3, // Higher frequency, smaller bubble
            secondary_amp: velocity * 0.25,  // Much quieter
        });
    }
}

impl Instrument for WaterDrop {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let freq = midi_to_freq(note);
        self.spawn_drop(freq, velocity);
    }

    fn note_off(&mut self, _note: u8) {
        // Water drops decay naturally, no explicit release needed
    }

    fn process(&mut self) -> f32 {
        let mut out = 0.0;
        let mut new_drops: Vec<(f32, f32)> = Vec::new();

        for drop in &mut self.drops {
            if !drop.active {
                continue;
            }

            let t = drop.time;
            if t > drop.duration * 3.0 || !drop.decay.is_active() {
                drop.active = false;
                continue;
            }

            // Check if it's time to spawn secondary ripple
            if !drop.spawned_secondary && t >= drop.secondary_time {
                drop.spawned_secondary = true;
                new_drops.push((drop.secondary_freq, drop.secondary_amp));
            }

            // Frequency chirp (quadratic sweep)
            let progress = (t / drop.duration).min(1.0);
            let freq =
                drop.freq_start + (drop.freq_end - drop.freq_start) * progress * progress;

            // Phase accumulation for clean frequency sweeps
            let dt = 1.0 / self.sample_rate;
            drop.phase += 2.0 * PI * freq * dt;
            if drop.phase > 2.0 * PI {
                drop.phase -= 2.0 * PI;
            }

            // Oscillator using accumulated phase
            let signal = drop.phase.sin();

            // Apply envelope
            let env = drop.decay.next_sample();
            let mut sample = signal * env * drop.amplitude;

            // Apply bandpass filter for more realistic resonance
            sample = drop.filter.process(sample);

            out += sample;
            drop.time += dt;
        }

        // Spawn secondary ripples (outside the borrow of self.drops)
        for (freq, amp) in new_drops {
            self.spawn_drop_inner(freq, amp, false);
        }

        // Clean up finished drops
        self.drops.retain(|d| d.active);

        out.clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        "Water Drop"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
    }
}
