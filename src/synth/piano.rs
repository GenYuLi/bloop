use crate::dsp::delay_line::DelayLine;
use crate::dsp::filter::{AllpassFilter, BiquadFilter, FilterType, OnePole};
use crate::dsp::noise::NoiseGen;
use crate::synth::instrument::{midi_to_freq, Instrument, ParamDescriptor};

const MAX_VOICES: usize = 16;

/// Register ranges for piano strings.
#[derive(Debug, Clone, Copy)]
enum Register {
    Bass,   // A0-B2  (MIDI 21-47)
    Tenor,  // C3-B3  (MIDI 48-59)
    Mid,    // C4-B5  (MIDI 60-83)
    Treble, // C6-C8  (MIDI 84-108)
}

impl Register {
    fn from_note(note: u8) -> Self {
        match note {
            0..=47 => Register::Bass,
            48..=59 => Register::Tenor,
            60..=83 => Register::Mid,
            _ => Register::Treble,
        }
    }

    /// Number of unison strings for this register.
    fn string_count(self) -> usize {
        match self {
            Register::Bass => 1,
            Register::Tenor => 2,
            Register::Mid | Register::Treble => 3,
        }
    }

    /// Allpass dispersion coefficient (negative = typical piano inharmonicity).
    /// Bass strings are thick → high dispersion; treble strings thin → low.
    fn dispersion_coeff(self) -> f32 {
        match self {
            Register::Bass => -0.70,
            Register::Tenor => -0.50,
            Register::Mid => -0.30,
            Register::Treble => -0.10,
        }
    }

    /// Loss coefficient added to OnePole for natural decay rate.
    /// Bass decays slowly; treble decays fast.
    /// Reduced values for longer sustain (closer to real piano behavior).
    fn loss_coeff(self) -> f32 {
        match self {
            Register::Bass => 0.005,
            Register::Tenor => 0.012,
            Register::Mid => 0.020,
            Register::Treble => 0.045,
        }
    }

    /// Hammer hardness as LP filter cutoff range (soft..hard) in Hz.
    fn hammer_cutoff_range(self) -> (f32, f32) {
        match self {
            Register::Bass => (500.0, 1500.0),
            Register::Tenor => (1000.0, 2500.0),
            Register::Mid => (1500.0, 3500.0),
            Register::Treble => (2000.0, 5000.0),
        }
    }

    /// Excitation burst duration in seconds.
    fn excitation_duration(self) -> f32 {
        match self {
            Register::Bass => 0.005,
            Register::Tenor => 0.004,
            Register::Mid => 0.003,
            Register::Treble => 0.002,
        }
    }
}

/// A single piano string modelled with a Commuted Waveguide.
///
/// Signal flow:
///   noise burst → soundboard BP filters → write into delay_line
///   delay_line read → dispersion allpass → loss filter → write back
struct PianoString {
    delay_line: DelayLine,
    loss_filter: OnePole,
    dispersion: AllpassFilter,
    active: bool,
    sample_count: u64,
}

impl PianoString {
    fn new(sample_rate: f32) -> Self {
        Self {
            delay_line: DelayLine::new((sample_rate / 27.5) as usize), // A0
            loss_filter: OnePole::new(0.05),
            dispersion: AllpassFilter::new(-0.3),
            active: false,
            sample_count: 0,
        }
    }

    /// Strike this string at the given frequency with commuted excitation.
    /// `brightness` (0-1) scales the hammer cutoff frequency.
    fn strike(
        &mut self,
        freq: f32,
        velocity: f32,
        register: Register,
        sample_rate: f32,
        rng: &mut NoiseGen,
        brightness: f32,
    ) {
        // Set up delay line for the target frequency
        self.delay_line = DelayLine::for_frequency(freq, sample_rate);

        // Configure dispersion
        self.dispersion = AllpassFilter::new(register.dispersion_coeff());

        // Configure loss filter
        self.loss_filter = OnePole::new(register.loss_coeff());

        // Generate excitation: noise burst shaped by hammer + soundboard
        let excitation_samples =
            (register.excitation_duration() * sample_rate) as usize;
        let (cutoff_lo, cutoff_hi) = register.hammer_cutoff_range();
        // Brightness scales the effective hammer hardness (0=mellow, 1=bright)
        let brightness_scale = 0.5 + brightness; // 0.5x to 1.5x
        let hammer_cutoff = (cutoff_lo + (cutoff_hi - cutoff_lo) * velocity) * brightness_scale;

        // Hammer filter (LP shapes brightness based on velocity)
        let mut hammer_lp =
            BiquadFilter::new(FilterType::LowPass, hammer_cutoff, 0.707, sample_rate);

        // Soundboard resonance filters (commuted into excitation)
        let mut sb_filters = [
            BiquadFilter::new(FilterType::BandPass, 80.0, 3.0, sample_rate),
            BiquadFilter::new(FilterType::BandPass, 200.0, 2.5, sample_rate),
            BiquadFilter::new(FilterType::BandPass, 500.0, 2.0, sample_rate),
        ];

        // Fill delay line with commuted excitation
        let len = self.delay_line.length();
        for i in 0..len {
            let excite = if i < excitation_samples {
                // Windowed noise burst
                let t = i as f32 / excitation_samples as f32;
                let window = (std::f32::consts::PI * t).sin(); // Hann-like half window
                rng.white() * velocity * window
            } else {
                0.0
            };

            // Apply hammer filter
            let hammered = hammer_lp.process(excite);

            // Apply soundboard resonance (commuted)
            // Increased resonance weights for richer body
            let sb = sb_filters[0].process(hammered) * 0.35
                + sb_filters[1].process(hammered) * 0.30
                + sb_filters[2].process(hammered) * 0.20
                + hammered * 0.55; // keep some direct signal

            self.delay_line.write(sb);
        }

        self.active = true;
        self.sample_count = 0;
    }

    fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        let output = self.delay_line.read();

        // Dispersion: shifts phases of upper partials
        let dispersed = self.dispersion.process(output);

        // Loss filter: frequency-dependent decay
        let filtered = self.loss_filter.process(dispersed);

        // Feed back (slight attenuation for overall energy loss)
        // Increased from 0.9995 to 0.99985 for longer sustain
        self.delay_line.write(filtered * 0.99985);

        self.sample_count += 1;

        // Deactivate when energy is negligible
        // Lowered threshold and raised minimum samples for longer sustain
        if self.sample_count > 8000 && output.abs() < 0.000005 {
            self.active = false;
        }

        output
    }

    /// Apply damper: rapidly increase loss to kill the string.
    fn damp(&mut self) {
        self.loss_filter.set_coeff(0.7);
    }
}

/// A piano key consisting of 1-3 unison strings with slight detuning.
///
/// Multiple strings per key produce the characteristic "chorus" beating
/// effect. Detuning is ±1.5 cents (very subtle).
struct PianoKey {
    strings: [PianoString; 3],
    string_count: u8,
    note: u8,
    active: bool,
    damped: bool,
}

impl PianoKey {
    fn new(sample_rate: f32, string_count: usize) -> Self {
        Self {
            strings: std::array::from_fn(|_| PianoString::new(sample_rate)),
            string_count: string_count as u8,
            note: 0,
            active: false,
            damped: true,
        }
    }

    fn strike(&mut self, note: u8, velocity: f32, sample_rate: f32, brightness: f32) {
        let register = Register::from_note(note);
        let base_freq = midi_to_freq(note);
        self.string_count = register.string_count() as u8;

        // Detune each string by ±1.5 cents for chorus beating
        let detune_cents = [-1.5, 0.0, 1.5];
        let mut rng = NoiseGen::new(note as u32 * 7919 + (velocity * 1000.0) as u32);

        for i in 0..self.string_count as usize {
            let cents_offset = detune_cents[i];
            let freq = base_freq * 2.0f32.powf(cents_offset / 1200.0);
            self.strings[i].strike(freq, velocity, register, sample_rate, &mut rng, brightness);
        }

        self.note = note;
        self.active = true;
        self.damped = false;
    }

    fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        let mut out = 0.0;
        let mut any_active = false;
        let count = self.string_count as usize;
        for i in 0..count {
            let s = self.strings[i].process();
            out += s;
            if self.strings[i].active {
                any_active = true;
            }
        }

        if !any_active {
            self.active = false;
        }

        // Normalize by sqrt of string count (preserves more energy than linear division)
        out / (count as f32).sqrt()
    }

    fn damp(&mut self) {
        if !self.damped {
            for i in 0..self.string_count as usize {
                self.strings[i].damp();
            }
            self.damped = true;
        }
    }
}

/// Commuted Waveguide Piano Synthesizer.
///
/// Based on Smith & Van Duyne (1995) — the key insight is that in a linear
/// system, convolution order can be commuted. The expensive soundboard
/// resonance is "baked" into the excitation signal, so each string only
/// needs a delay line + simple filters at runtime.
///
/// Features:
/// - 16-voice polyphony with voice stealing
/// - Register-dependent parameters (bass/tenor/mid/treble)
/// - Multi-string unison with ±1.5 cent detuning for chorus beating
/// - Allpass dispersion for inharmonicity
/// - Damper simulation (note_off → fast decay)
/// - Sustain pedal support
pub struct Piano {
    voices: [PianoKey; MAX_VOICES],
    sample_rate: f32,
    sustain_pedal: bool,
    /// Notes waiting to be damped when sustain pedal is released.
    sustained_notes: Vec<u8>,
    /// Output gain scaling (default 0.40)
    pub output_gain: f32,
    /// Brightness control: 0=mellow, 1=bright (default 0.5)
    pub brightness: f32,
}

impl Piano {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            voices: std::array::from_fn(|_| PianoKey::new(sample_rate, 3)),
            sample_rate,
            sustain_pedal: false,
            sustained_notes: Vec::new(),
            output_gain: 0.40,
            brightness: 0.5,
        }
    }

    /// Find the voice currently playing a specific note.
    fn find_voice_for_note(&self, note: u8) -> Option<usize> {
        self.voices
            .iter()
            .position(|v| v.active && v.note == note)
    }

    /// Find a free voice, or steal the oldest/quietest one.
    fn allocate_voice(&mut self, note: u8) -> usize {
        // Reuse voice already playing same note
        if let Some(idx) = self.find_voice_for_note(note) {
            return idx;
        }

        // Find an inactive voice
        if let Some(idx) = self.voices.iter().position(|v| !v.active) {
            return idx;
        }

        // Voice stealing: pick the oldest and quietest
        self.voices
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| {
                let a_age = a.strings[0].sample_count;
                let b_age = b.strings[0].sample_count;
                a_age.cmp(&b_age)
            })
            .map(|(i, _)| i)
            .unwrap_or(0)
    }
}

impl Instrument for Piano {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let sr = self.sample_rate;
        let brightness = self.brightness;

        let idx = self.allocate_voice(note);

        // Strike the voice (string_count is set inside strike based on register)
        self.voices[idx].strike(note, velocity, sr, brightness);
    }

    fn note_off(&mut self, note: u8) {
        if self.sustain_pedal {
            // Don't damp — just remember to damp later
            if !self.sustained_notes.contains(&note) {
                self.sustained_notes.push(note);
            }
            return;
        }

        if let Some(idx) = self.find_voice_for_note(note) {
            self.voices[idx].damp();
        }
    }

    fn process(&mut self) -> f32 {
        let mut out = 0.0;
        for voice in &mut self.voices {
            out += voice.process();
        }
        // Scale down to prevent clipping with many simultaneous voices
        out * self.output_gain
    }

    fn name(&self) -> &str {
        "Piano"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "output_gain", name: "Output Gain",
                min: 0.1, max: 1.0, default: 0.40, value: self.output_gain,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "brightness", name: "Brightness",
                min: 0.0, max: 1.0, default: 0.5, value: self.brightness,
                unit: "", step: 0.01,
            },
        ]
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            "output_gain" => self.output_gain = value.clamp(0.1, 1.0),
            "brightness" => self.brightness = value.clamp(0.0, 1.0),
            _ => return Err(format!("Unknown piano param: '{}'", id)),
        }
        Ok(())
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "output_gain" => Some(self.output_gain),
            "brightness" => Some(self.brightness),
            _ => None,
        }
    }
}
