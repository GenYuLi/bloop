use crate::dsp::delay_line::DelayLine;
use crate::dsp::filter::{BiquadFilter, FilterType, OnePole};
use crate::dsp::noise::NoiseGen;
use crate::synth::instrument::{midi_to_freq, Instrument, ParamDescriptor};

const MAX_VOICES: usize = 6; // A guitar has 6 strings

/// A single guitar string using Extended Karplus-Strong synthesis.
///
/// Improvements over basic KS:
/// 1. Fractional delay interpolation for accurate pitch
/// 2. Two-point averaging filter (classic KS damping)
/// 3. Frequency-dependent damping (higher notes decay faster)
/// 4. Shaped noise excitation at the pluck point
struct GuitarString {
    delay_line: DelayLine,
    /// Classic KS two-point average filter for string damping
    prev_sample: f32,
    /// Additional one-pole smoothing for frequency-dependent decay
    damping_filter: OnePole,
    sample_count: u64,
    note: u8,
    active: bool,
    /// Feedback coefficient for the delay line (controls sustain)
    feedback: f32,
    /// KS averaging blend: weight for current sample vs previous
    ks_blend: f32,
}

impl GuitarString {
    fn new(sample_rate: f32) -> Self {
        Self {
            delay_line: DelayLine::new((sample_rate / 80.0) as usize), // lowest note ~80Hz
            prev_sample: 0.0,
            damping_filter: OnePole::new(0.1),
            note: 0,
            active: false,
            sample_count: 0,
            feedback: 0.9997,
            ks_blend: 0.55,
        }
    }

    fn pluck(&mut self, note: u8, velocity: f32, sample_rate: f32, feedback: f32, ks_blend: f32) {
        let freq = midi_to_freq(note);
        self.delay_line = DelayLine::for_frequency(freq, sample_rate);

        self.feedback = feedback;
        self.ks_blend = ks_blend;

        // Higher notes get more damping (strings lose energy faster at high frequencies)
        // Reduced range (0.02-0.08) for longer sustain
        let brightness = 0.02 + 0.06 * (1.0 - note as f32 / 127.0);
        self.damping_filter = OnePole::new(brightness);
        self.prev_sample = 0.0;

        // Fill delay line with shaped noise burst (excitation)
        let mut rng = NoiseGen::new(note as u32 * 1000 + (velocity * 100.0) as u32);
        let len = self.delay_line.length();
        self.delay_line.fill_with(|i| {
            let pos = i as f32 / len as f32;
            // Shape: emphasize the pluck point (around 1/7 of string length)
            // This creates the characteristic brightness of a guitar pluck
            let pluck_pos = 0.14;
            let shape = (std::f32::consts::PI * pos / pluck_pos).sin().abs();
            rng.white() * velocity * shape.min(1.0)
        });

        self.note = note;
        self.active = true;
        self.sample_count = 0;
    }

    fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        // Read with fractional delay interpolation for accurate pitch
        let output = self.delay_line.read();

        // Classic Karplus-Strong: two-point averaging filter
        // Asymmetric blend (0.55/0.45) preserves slightly more brightness
        let averaged = self.ks_blend * output + (1.0 - self.ks_blend) * self.prev_sample;
        self.prev_sample = output;

        // Additional frequency-dependent smoothing
        let filtered = self.damping_filter.process(averaged);

        // Feed back into the delay line with configurable feedback
        self.delay_line.write(filtered * self.feedback);

        self.sample_count += 1;

        // Check if string has decayed enough to deactivate
        // Lowered threshold and raised minimum samples for longer sustain
        if self.sample_count > 4000 && output.abs() < 0.00001 {
            self.active = false;
        }

        output
    }

    fn mute(&mut self) {
        // Increase damping to simulate palm-muting or finger-muting
        self.damping_filter.set_coeff(0.9);
    }
}

/// Guitar body resonance model.
///
/// Simulates the acoustic guitar body as a set of resonant formants.
/// These peaks color the raw string sound with the warmth and character
/// of a wooden body.
struct BodyResonance {
    filters: [BiquadFilter; 3],
}

impl BodyResonance {
    fn new(sample_rate: f32) -> Self {
        Self {
            filters: [
                // Low body resonance (~100Hz, warm bass)
                BiquadFilter::new(FilterType::BandPass, 100.0, 2.0, sample_rate),
                // Mid body resonance (~250Hz, wood character)
                BiquadFilter::new(FilterType::BandPass, 250.0, 1.5, sample_rate),
                // Upper body resonance (~450Hz, presence)
                BiquadFilter::new(FilterType::BandPass, 450.0, 1.0, sample_rate),
            ],
        }
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.filters[0].set_params(100.0, 2.0, rate);
        self.filters[1].set_params(250.0, 1.5, rate);
        self.filters[2].set_params(450.0, 1.0, rate);
    }

    fn process(&mut self, input: f32) -> f32 {
        // Mix body resonance with dry signal
        let body = self.filters[0].process(input) * 0.3
            + self.filters[1].process(input) * 0.25
            + self.filters[2].process(input) * 0.15;
        // Blend: mostly dry string + some body coloring
        input * 0.65 + body
    }
}

/// Guitar synthesizer using Extended Karplus-Strong algorithm.
///
/// Features:
/// - 6-string polyphony
/// - Fractional delay for accurate pitch
/// - Classic KS two-point averaging for natural damping
/// - Acoustic body resonance model
/// - Strum support with configurable stagger delay
pub struct Guitar {
    strings: [GuitarString; MAX_VOICES],
    body: BodyResonance,
    sample_rate: f32,
    /// Pending strum notes: (note, velocity, delay_in_samples)
    strum_queue: Vec<(u8, f32, u32)>,
    strum_counter: u32,
    /// Body resonance mix: 1.0 = full acoustic body, 0.0 = dry string only.
    /// Set to 0.0 for electric guitar (solid body).
    pub body_mix: f32,
    /// Output gain scaling (default 0.5)
    pub output_gain: f32,
    /// Feedback coefficient for string delay lines (default 0.9997)
    pub feedback: f32,
    /// Brightness control: 0=dark, 1=bright (default 0.5)
    pub brightness: f32,
}

impl Guitar {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            strings: std::array::from_fn(|_| GuitarString::new(sample_rate)),
            body: BodyResonance::new(sample_rate),
            sample_rate,
            strum_queue: Vec::new(),
            strum_counter: 0,
            body_mix: 1.0,
            output_gain: 0.5,
            feedback: 0.9997,
            brightness: 0.5,
        }
    }

    /// Strum a chord: triggers multiple notes with a slight stagger (~10-20ms between strings).
    pub fn strum(&mut self, notes: &[u8], velocity: f32, stagger_ms: f32) {
        let stagger_samples = (stagger_ms * self.sample_rate / 1000.0) as u32;
        for (i, &note) in notes.iter().enumerate() {
            self.strum_queue.push((note, velocity, i as u32 * stagger_samples));
        }
        self.strum_counter = 0;
    }

    fn find_string_for_note(&self, note: u8) -> Option<usize> {
        self.strings
            .iter()
            .position(|s| s.active && s.note == note)
    }

    fn find_free_string(&self) -> usize {
        // Find an inactive string
        if let Some(idx) = self.strings.iter().position(|s| !s.active) {
            return idx;
        }
        // Steal the oldest string
        self.strings
            .iter()
            .enumerate()
            .max_by_key(|(_, s)| s.sample_count)
            .map(|(i, _)| i)
            .unwrap_or(0)
    }
}

impl Instrument for Guitar {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let idx = self.find_free_string();
        let sr = self.sample_rate;
        let fb = self.feedback;
        let ks = 0.5 + 0.1 * self.brightness; // brightness adjusts KS blend
        self.strings[idx].pluck(note, velocity, sr, fb, ks);
    }

    fn note_off(&mut self, note: u8) {
        // Guitar strings ring out naturally, but we can dampen them
        if let Some(idx) = self.find_string_for_note(note) {
            self.strings[idx].mute();
        }
    }

    fn process(&mut self) -> f32 {
        // Process strum queue
        if !self.strum_queue.is_empty() {
            let sr = self.sample_rate;
            let counter = self.strum_counter;

            // Collect notes to trigger into a fixed-size buffer
            let mut to_trigger: [(u8, f32); 6] = [(0, 0.0); 6];
            let mut trigger_count = 0;
            for &(note, vel, delay) in &self.strum_queue {
                if delay == counter && trigger_count < 6 {
                    to_trigger[trigger_count] = (note, vel);
                    trigger_count += 1;
                }
            }

            let fb = self.feedback;
            let ks = 0.5 + 0.1 * self.brightness;
            for &(note, vel) in &to_trigger[..trigger_count] {
                let idx = self.find_free_string();
                self.strings[idx].pluck(note, vel, sr, fb, ks);
            }

            self.strum_counter += 1;
            // Remove triggered notes
            self.strum_queue.retain(|&(_, _, delay)| delay > self.strum_counter - 1);
        }

        let mut out = 0.0;
        for string in &mut self.strings {
            out += string.process();
        }
        // Scale down to prevent clipping with multiple strings
        let dry = out * self.output_gain;

        // Apply body resonance for acoustic guitar character
        // body_mix=1.0: full acoustic body, body_mix=0.0: dry only (electric)
        let shaped = if self.body_mix > 0.001 {
            let body_out = self.body.process(dry);
            dry * (1.0 - self.body_mix) + body_out * self.body_mix
        } else {
            dry
        };

        shaped
    }

    fn name(&self) -> &str {
        "Guitar"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.body.set_sample_rate(rate);
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "output_gain", name: "Output Gain",
                min: 0.1, max: 1.0, default: 0.5, value: self.output_gain,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "feedback", name: "Feedback",
                min: 0.990, max: 0.9999, default: 0.9997, value: self.feedback,
                unit: "", step: 0.0001,
            },
            ParamDescriptor {
                id: "brightness", name: "Brightness",
                min: 0.0, max: 1.0, default: 0.5, value: self.brightness,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "body_mix", name: "Body Mix",
                min: 0.0, max: 1.0, default: 1.0, value: self.body_mix,
                unit: "", step: 0.01,
            },
        ]
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            "output_gain" => self.output_gain = value.clamp(0.1, 1.0),
            "feedback" => self.feedback = value.clamp(0.990, 0.9999),
            "brightness" => self.brightness = value.clamp(0.0, 1.0),
            "body_mix" => self.body_mix = value.clamp(0.0, 1.0),
            _ => return Err(format!("Unknown guitar param: '{}'", id)),
        }
        Ok(())
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "output_gain" => Some(self.output_gain),
            "feedback" => Some(self.feedback),
            "brightness" => Some(self.brightness),
            "body_mix" => Some(self.body_mix),
            _ => None,
        }
    }
}
