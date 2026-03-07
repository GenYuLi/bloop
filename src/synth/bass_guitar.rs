use crate::dsp::delay_line::DelayLine;
use crate::dsp::filter::OnePole;
use crate::dsp::graph::node::DspNode;
use crate::dsp::graph::nodes::modal::ModalBank;
use crate::dsp::graph::nodes::processors::DispersionAllpass;
use crate::dsp::noise::NoiseGen;
use crate::synth::instrument::{midi_to_freq, Instrument, ParamDescriptor};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const MAX_VOICES: usize = 4;

/// Maximum pitch bend range (semitones)
const MAX_BEND_DOWN: f32 = 2.5;

/// Bass strings have longer sustain than guitar
const DEFAULT_FEEDBACK: f32 = 0.99985;

/// Bass string damping — less high-frequency content than guitar
const DEFAULT_DAMPING: f32 = 0.08;

/// KS blend factor
const DEFAULT_KS_BLEND: f32 = 0.52;

/// Body excitation decay (~120ms for bass body knock)
const BODY_EXCITATION_DECAY: f32 = 0.999_81;
const BODY_EXCITATION_VEL_SCALE: f32 = 0.5;
const BODY_EXCITATION_MAX: f32 = 1.2;
const BODY_EXCITATION_THRESHOLD: f32 = 0.0001;

/// String → body coupling (bass body is larger, more coupling)
const STRING_BODY_COUPLING: f32 = 0.07;

/// Dispersion for bass strings (more inharmonicity in thicker strings)
const BASS_DISPERSION_STAGES: usize = 3;
const BASS_DISPERSION_COEFF: f32 = -0.25;

// ---------------------------------------------------------------------------
// Pluck style
// ---------------------------------------------------------------------------

/// Bass playing technique affects excitation signal.
#[derive(Debug, Clone, Copy, PartialEq)]
enum PluckStyle {
    /// Fingerstyle: smooth, round attack (large pluck width)
    Finger,
    /// Pick: sharper attack, more high-frequency content
    Pick,
    /// Slap: percussive, string hits frets → bright burst
    Slap,
    /// Pop: string pulled and snapped back → very bright, percussive
    Pop,
}

// ---------------------------------------------------------------------------
// BassString
// ---------------------------------------------------------------------------

struct BassString {
    delay_line: DelayLine,
    prev_sample: f32,
    damping_filter: OnePole,
    dispersion: DispersionAllpass,
    sample_count: u64,
    note: u8,
    active: bool,
    feedback: f32,
    ks_blend: f32,
    base_delay: f32,
}

impl BassString {
    fn new(sample_rate: f32) -> Self {
        // Bass needs larger buffer for low frequencies (E1 = 41Hz → ~1075 samples)
        let max_delay = (sample_rate / 30.0) as usize;
        Self {
            delay_line: DelayLine::new(max_delay),
            prev_sample: 0.0,
            damping_filter: OnePole::new(DEFAULT_DAMPING),
            dispersion: DispersionAllpass::new(0, 0.5),
            sample_count: 0,
            note: 0,
            active: false,
            feedback: DEFAULT_FEEDBACK,
            ks_blend: DEFAULT_KS_BLEND,
            base_delay: 0.0,
        }
    }

    fn pluck(
        &mut self,
        note: u8,
        velocity: f32,
        sample_rate: f32,
        feedback: f32,
        brightness: f32,
        style: PluckStyle,
    ) {
        let base_freq = midi_to_freq(note);
        self.base_delay = sample_rate / base_freq;

        let min_freq = base_freq / 2.0_f32.powf(MAX_BEND_DOWN / 12.0);
        let max_delay = sample_rate / min_freq;
        let buf_size = (max_delay.ceil() as usize) + 2;

        self.delay_line = DelayLine::new(buf_size);
        self.feedback = feedback;
        self.ks_blend = DEFAULT_KS_BLEND;

        // Style-dependent damping: slap/pop brighter, finger darker
        let damping_coeff = match style {
            PluckStyle::Finger => 0.06 + 0.04 * (1.0 - brightness),
            PluckStyle::Pick => 0.04 + 0.03 * (1.0 - brightness),
            PluckStyle::Slap => 0.02 + 0.02 * (1.0 - brightness),
            PluckStyle::Pop => 0.015 + 0.015 * (1.0 - brightness),
        };
        self.damping_filter = OnePole::new(damping_coeff);
        self.prev_sample = 0.0;

        self.dispersion = DispersionAllpass::new(BASS_DISPERSION_STAGES, BASS_DISPERSION_COEFF);

        // Style-dependent excitation
        let base_len = self.base_delay.round() as usize;
        let mut rng = NoiseGen::new(note as u32 * 1000 + (velocity * 100.0) as u32);

        let (pluck_pos, envelope_sharpness) = match style {
            PluckStyle::Finger => (0.15, 1.0),  // wide, smooth
            PluckStyle::Pick => (0.12, 1.5),     // narrower
            PluckStyle::Slap => (0.02, 3.0),     // very near bridge, sharp
            PluckStyle::Pop => (0.05, 2.5),      // near bridge, snappy
        };

        self.delay_line.fill_with(|i| {
            if i < base_len {
                let pos = i as f32 / base_len as f32;
                let shape = (std::f32::consts::PI * pos / pluck_pos)
                    .sin()
                    .abs()
                    .powf(1.0 / envelope_sharpness);
                rng.white() * velocity * shape.min(1.0)
            } else {
                0.0
            }
        });

        self.note = note;
        self.active = true;
        self.sample_count = 0;
    }

    fn process(&mut self, pitch_offset_semitones: f32) -> f32 {
        if !self.active {
            return 0.0;
        }

        let desired_delay = self.base_delay / 2.0_f32.powf(pitch_offset_semitones / 12.0);
        let buf_len = self.delay_line.length() as f32;
        let forward_offset = (buf_len - desired_delay).max(0.0);

        let output = self.delay_line.read_at_fractional(forward_offset);

        let averaged = self.ks_blend * output + (1.0 - self.ks_blend) * self.prev_sample;
        self.prev_sample = output;

        let mut dispersed_out = [0.0f32];
        self.dispersion.process_sample(&[averaged], &mut dispersed_out);
        let dispersed = dispersed_out[0];

        let filtered = self.damping_filter.process(dispersed);
        self.delay_line.write(filtered * self.feedback);

        self.sample_count += 1;
        // Bass strings ring longer — use higher threshold before auto-stop
        if self.sample_count > 8000 && output.abs() < 0.00001 {
            self.active = false;
        }

        output
    }

    fn mute(&mut self) {
        self.damping_filter.set_coeff(0.9);
    }
}

// ---------------------------------------------------------------------------
// BassGuitar
// ---------------------------------------------------------------------------

/// Physical-modeled bass guitar synthesizer.
///
/// 4-string bass using extended Karplus-Strong synthesis with:
/// - Style-dependent excitation (finger, pick, slap, pop)
/// - DispersionAllpass for thick-string inharmonicity
/// - ModalBank body resonator (bass body model)
/// - Longer sustain and lower damping than guitar
pub struct BassGuitar {
    strings: [BassString; MAX_VOICES],
    body: ModalBank,
    sample_rate: f32,

    // Parameters
    pub body_mix: f32,
    pub output_gain: f32,
    pub feedback: f32,
    pub brightness: f32,
    pub pitch_bend: f32,
    pub vibrato_rate: f32,
    pub vibrato_depth: f32,
    /// 0=finger, 1=pick, 2=slap, 3=pop
    pub style: f32,

    vibrato_phase: f32,
    body_excitation: f32,
    body_noise: NoiseGen,
}

impl BassGuitar {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            strings: std::array::from_fn(|_| BassString::new(sample_rate)),
            body: ModalBank::bass_guitar(sample_rate),
            sample_rate,
            body_mix: 0.8,
            output_gain: 0.6,
            feedback: DEFAULT_FEEDBACK,
            brightness: 0.4,
            pitch_bend: 0.0,
            vibrato_rate: 0.0,
            vibrato_depth: 0.0,
            style: 0.0,
            vibrato_phase: 0.0,
            body_excitation: 0.0,
            body_noise: NoiseGen::new(77),
        }
    }

    fn current_style(&self) -> PluckStyle {
        match self.style.round() as i32 {
            0 => PluckStyle::Finger,
            1 => PluckStyle::Pick,
            2 => PluckStyle::Slap,
            _ => PluckStyle::Pop,
        }
    }

    fn find_string_for_note(&self, note: u8) -> Option<usize> {
        self.strings
            .iter()
            .position(|s| s.active && s.note == note)
    }

    fn find_free_string(&self) -> usize {
        if let Some(idx) = self.strings.iter().position(|s| !s.active) {
            return idx;
        }
        self.strings
            .iter()
            .enumerate()
            .max_by_key(|(_, s)| s.sample_count)
            .map(|(i, _)| i)
            .unwrap_or(0)
    }
}

impl Instrument for BassGuitar {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let idx = self.find_free_string();
        self.strings[idx].pluck(
            note,
            velocity,
            self.sample_rate,
            self.feedback,
            self.brightness,
            self.current_style(),
        );
        self.body_excitation = (self.body_excitation + velocity * BODY_EXCITATION_VEL_SCALE)
            .min(BODY_EXCITATION_MAX);
    }

    fn note_off(&mut self, note: u8) {
        if let Some(idx) = self.find_string_for_note(note) {
            self.strings[idx].mute();
        }
    }

    fn process(&mut self) -> f32 {
        // Vibrato LFO
        let vibrato_semitones = (self.vibrato_depth / 100.0) * self.vibrato_phase.sin();
        self.vibrato_phase +=
            2.0 * std::f32::consts::PI * self.vibrato_rate / self.sample_rate;
        if self.vibrato_phase >= 2.0 * std::f32::consts::PI {
            self.vibrato_phase -= 2.0 * std::f32::consts::PI;
        }
        let total_pitch = self.pitch_bend + vibrato_semitones;

        let mut string_mix = 0.0;
        for string in &mut self.strings {
            string_mix += string.process(total_pitch);
        }

        let dry = string_mix * self.output_gain;

        // Body resonance
        if self.body_mix > 0.001 {
            let burst = if self.body_excitation > BODY_EXCITATION_THRESHOLD {
                let noise = self.body_noise.white() * self.body_excitation;
                self.body_excitation *= BODY_EXCITATION_DECAY;
                noise
            } else {
                self.body_excitation = 0.0;
                0.0
            };
            let body_input = dry * STRING_BODY_COUPLING + burst;
            let body_out = self.body.process_one(body_input);
            dry + body_out * self.body_mix
        } else {
            dry
        }
    }

    fn name(&self) -> &str {
        "Bass Guitar"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.body.set_sample_rate(rate);
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "output_gain", name: "Output Gain",
                min: 0.1, max: 1.0, default: 0.6, value: self.output_gain,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "feedback", name: "Feedback",
                min: 0.990, max: 0.9999, default: DEFAULT_FEEDBACK, value: self.feedback,
                unit: "", step: 0.0001,
            },
            ParamDescriptor {
                id: "brightness", name: "Brightness",
                min: 0.0, max: 1.0, default: 0.4, value: self.brightness,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "body_mix", name: "Body Mix",
                min: 0.0, max: 1.0, default: 0.8, value: self.body_mix,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "style", name: "Style",
                min: 0.0, max: 3.0, default: 0.0, value: self.style,
                unit: "", step: 1.0,
            },
            ParamDescriptor {
                id: "pitch_bend", name: "Pitch Bend",
                min: -12.0, max: 12.0, default: 0.0, value: self.pitch_bend,
                unit: "st", step: 0.1,
            },
            ParamDescriptor {
                id: "vibrato_rate", name: "Vibrato Rate",
                min: 0.0, max: 10.0, default: 0.0, value: self.vibrato_rate,
                unit: "Hz", step: 0.1,
            },
            ParamDescriptor {
                id: "vibrato_depth", name: "Vibrato Depth",
                min: 0.0, max: 100.0, default: 0.0, value: self.vibrato_depth,
                unit: "ct", step: 1.0,
            },
        ]
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            "output_gain" => self.output_gain = value.clamp(0.1, 1.0),
            "feedback" => self.feedback = value.clamp(0.990, 0.9999),
            "brightness" => self.brightness = value.clamp(0.0, 1.0),
            "body_mix" => self.body_mix = value.clamp(0.0, 1.0),
            "style" => self.style = value.clamp(0.0, 3.0),
            "pitch_bend" => self.pitch_bend = value.clamp(-12.0, 12.0),
            "vibrato_rate" => self.vibrato_rate = value.clamp(0.0, 10.0),
            "vibrato_depth" => self.vibrato_depth = value.clamp(0.0, 100.0),
            _ => return Err(format!("Unknown bass_guitar param: '{}'", id)),
        }
        Ok(())
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "output_gain" => Some(self.output_gain),
            "feedback" => Some(self.feedback),
            "brightness" => Some(self.brightness),
            "body_mix" => Some(self.body_mix),
            "style" => Some(self.style),
            "pitch_bend" => Some(self.pitch_bend),
            "vibrato_rate" => Some(self.vibrato_rate),
            "vibrato_depth" => Some(self.vibrato_depth),
            _ => None,
        }
    }
}
