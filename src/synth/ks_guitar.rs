use crate::dsp::delay_line::DelayLine;
use crate::dsp::filter::{BiquadFilter, FilterType, OnePole};
use crate::dsp::graph::node::DspNode;
use crate::dsp::graph::nodes::modal::ModalBank;
use crate::dsp::graph::nodes::processors::DispersionAllpass;
use crate::dsp::graph::nodes::string_coupler::StringCoupler;
use crate::dsp::noise::NoiseGen;
use crate::synth::instrument::{midi_to_freq, Instrument, ParamDescriptor};

// ---------------------------------------------------------------------------
// Body excitation constants
// ---------------------------------------------------------------------------

const BODY_EXCITATION_DECAY: f32 = 0.999_717;
const BODY_EXCITATION_VEL_SCALE: f32 = 0.14;
const BODY_EXCITATION_MAX: f32 = 1.5;
const BODY_EXCITATION_THRESHOLD: f32 = 0.0001;
const STRING_BODY_COUPLING: f32 = 0.12;
/// Body burst scales linearly from BURST_MIN_FREQ (near-zero) to BURST_FULL_FREQ (full).
const BODY_BURST_FULL_FREQ: f32 = 200.0;
const BODY_BURST_MIN_FREQ: f32 = 55.0;
const BODY_EXCITE_LPF_MULT: f32 = 4.0;

// ---------------------------------------------------------------------------
// EKS loop filter constants
// ---------------------------------------------------------------------------

/// EKS Nyquist gain at C2 (≈65 Hz): controls per-trip high-freq loss.
const EKS_G_N_C2: f32 = 0.41;
/// Linear ramp span across 5 octaves (C2 to C7).
const EKS_G_N_SPAN: f32 = 0.60;
const EKS_BRIGHTNESS_GAIN: f32 = 0.06;
const EKS_VEL_GAIN: f32 = 0.04;

/// Micro-jitter breaks perfect KS periodicity for a more organic sound.
const STRING_JITTER_AMP: f32 = 0.0008;

const MAX_VOICES: usize = 6;

// ---------------------------------------------------------------------------
// EKS loop filter (Jaffe & Smith 1983 extension)
// ---------------------------------------------------------------------------

/// H(z) = (b0 + b1·z⁻¹) — 2-tap FIR that approximates 1/f² harmonic decay.
/// DC gain = 1.0, Nyquist gain = g_N.
struct EksFilter {
    b0: f32,
    b1: f32,
    state: f32,
}

impl EksFilter {
    fn new(g_n: f32) -> Self {
        Self { b0: (1.0 + g_n) / 2.0, b1: (1.0 - g_n) / 2.0, state: 0.0 }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.state;
        self.state = x;
        y
    }
}

// ---------------------------------------------------------------------------
// KS string voice
// ---------------------------------------------------------------------------

struct KsString {
    delay_line: DelayLine,
    prev_sample: f32,
    damping_filter: EksFilter,
    dispersion: DispersionAllpass,
    sample_count: u64,
    note: u8,
    active: bool,
    feedback: f32,
    ks_blend: f32,
    base_delay: f32,
    sample_rate: f32,
    pluck_count: u32,
}

impl KsString {
    const MAX_BEND_DOWN: f32 = 2.5;

    fn new(sample_rate: f32) -> Self {
        Self {
            delay_line: DelayLine::new((sample_rate / 80.0) as usize),
            prev_sample: 0.0,
            damping_filter: EksFilter::new(0.8),
            dispersion: DispersionAllpass::new(0, 0.5),
            sample_count: 0,
            note: 0,
            active: false,
            feedback: 0.9997,
            ks_blend: 0.55,
            base_delay: 0.0,
            sample_rate,
            pluck_count: 0,
        }
    }

    fn pluck(
        &mut self,
        note: u8,
        velocity: f32,
        sample_rate: f32,
        feedback: f32,
        ks_blend: f32,
        brightness: f32,
        pluck_pos: f32,
        _pick_width_mm: f32,
        dispersion_stages: usize,
        dispersion_coeff: f32,
    ) {
        let base_freq = midi_to_freq(note);
        self.base_delay = sample_rate / base_freq;

        let min_freq = base_freq / 2.0_f32.powf(Self::MAX_BEND_DOWN / 12.0);
        let max_delay = sample_rate / min_freq;
        let buf_size = (max_delay.ceil() as usize) + 2;

        self.delay_line = DelayLine::new(buf_size);
        self.feedback = feedback;
        self.ks_blend = ks_blend;

        // EKS Nyquist gain: lower pitch → stronger high-freq damping → warmer tone
        let freq_norm = (base_freq / 440.0).log2().clamp(-3.0, 2.0);
        let g_n_base = EKS_G_N_C2 + EKS_G_N_SPAN * (freq_norm + 3.0) / 5.0;
        let g_n = (g_n_base + EKS_BRIGHTNESS_GAIN * brightness + EKS_VEL_GAIN * velocity)
            .clamp(0.40, 0.95);
        self.damping_filter = EksFilter::new(g_n);
        self.sample_rate = sample_rate;
        self.prev_sample = 0.0;

        self.dispersion = DispersionAllpass::new(dispersion_stages, dispersion_coeff);

        // LP-filtered noise burst shaped by pluck position
        let harmonic_mult = 2.0 + 8.0 * brightness;
        let excitation_cutoff = (base_freq * harmonic_mult).clamp(200.0, sample_rate * 0.45);
        let mut excitation_lp =
            BiquadFilter::new(FilterType::LowPass, excitation_cutoff, 0.707, sample_rate);

        self.pluck_count = self.pluck_count.wrapping_add(1);
        let base_len = self.base_delay.round() as usize;
        let mut rng = NoiseGen::new(
            note as u32 * 997
                + (velocity * 100.0) as u32
                + self.pluck_count.wrapping_mul(65537),
        );
        let mut raw_excitation = [0.0f32; 1024];
        let len = base_len.min(1024);
        for i in 0..len {
            let pos = i as f32 / base_len as f32;
            let shape = (std::f32::consts::PI * pos / pluck_pos).sin().abs();
            raw_excitation[i] = rng.white() * velocity * shape.min(1.0);
        }

        let mut filtered = [0.0f32; 1024];
        for i in 0..len {
            filtered[i] = excitation_lp.process(raw_excitation[i]);
        }
        excitation_lp.reset();
        for i in 0..len {
            filtered[i] = excitation_lp.process(filtered[i]);
        }

        let raw_energy: f32 = raw_excitation[..len].iter().map(|x| x * x).sum();
        let filt_energy: f32 = filtered[..len].iter().map(|x| x * x).sum();
        let norm = if filt_energy > 1e-10 { (raw_energy / filt_energy).sqrt() } else { 1.0 };

        self.delay_line.fill_with(|i| {
            if i < len { filtered[i] * norm } else { 0.0 }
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

        let filtered = self.damping_filter.process(dispersed_out[0]);

        // Micro-jitter: breaks perfect periodicity for organic feel
        let jitter_bits = self.sample_count.wrapping_mul(2654435761) >> 16;
        let jitter = (jitter_bits as i32 as f32) / 2_147_483_648.0 * STRING_JITTER_AMP;

        self.delay_line.write((filtered + jitter) * self.feedback);

        self.sample_count += 1;
        if self.sample_count > 4000 && output.abs() < 0.00001 {
            self.active = false;
        }

        output
    }

    fn mute(&mut self) {
        self.damping_filter = EksFilter::new(0.05);
    }
}

// ---------------------------------------------------------------------------
// KsGuitar: Karplus-Strong acoustic guitar
// ---------------------------------------------------------------------------

/// Karplus-Strong acoustic guitar with EKS loop filter, dispersion allpass,
/// and ModalBank body resonator.
///
/// Characteristic sound: bright, immediate attack with a certain "electronic"
/// warmth. Vibrato and pitch-bend are fully supported (delay-line pitch mod).
/// Use `acoustic_guitar` for the modal synthesis version with physically
/// correct per-harmonic T60.
pub struct KsGuitar {
    strings: [KsString; MAX_VOICES],
    body: ModalBank,
    string_coupler: StringCoupler,
    sample_rate: f32,
    strum_queue: Vec<(u8, f32, u32)>,
    strum_counter: u32,

    pub body_mix: f32,
    pub output_gain: f32,
    pub feedback: f32,
    pub brightness: f32,
    pub pitch_bend: f32,
    pub vibrato_rate: f32,
    pub vibrato_depth: f32,
    pub pluck_pos: f32,
    pub pick_width: f32,
    pub dispersion_stages: f32,
    pub dispersion_coeff: f32,
    pub body_type: f32,
    pub sympathetic_mix: f32,

    vibrato_phase: f32,
    body_excitation: f32,
    body_noise: NoiseGen,
    body_excite_lpf: OnePole,
}

impl KsGuitar {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            strings: std::array::from_fn(|_| KsString::new(sample_rate)),
            body: ModalBank::classical_guitar(sample_rate),
            string_coupler: StringCoupler::new(sample_rate),
            sample_rate,
            strum_queue: Vec::new(),
            strum_counter: 0,
            body_mix: 1.0,
            output_gain: 0.5,
            feedback: 0.9998,
            brightness: 0.5,
            pitch_bend: 0.0,
            vibrato_rate: 0.0,
            vibrato_depth: 0.0,
            pluck_pos: 0.14,
            pick_width: 2.0,
            dispersion_stages: 0.0,
            dispersion_coeff: 0.5,
            body_type: 0.0,
            sympathetic_mix: 0.15,
            vibrato_phase: 0.0,
            body_excitation: 0.0,
            body_noise: NoiseGen::new(42),
            body_excite_lpf: OnePole::new(0.1),
        }
    }

    pub fn classical(sample_rate: f32) -> Self {
        let mut g = Self::new(sample_rate);
        g.body = ModalBank::classical_guitar(sample_rate);
        g.pluck_pos = 0.17;
        g.pick_width = 8.0;
        g.dispersion_stages = 0.0;
        g.brightness = 0.35;
        g.body_type = 0.0;
        g.sympathetic_mix = 0.12;
        g
    }

    pub fn steel_string(sample_rate: f32) -> Self {
        let mut g = Self::new(sample_rate);
        g.body = ModalBank::dreadnought(sample_rate);
        g.pluck_pos = 0.14;
        g.pick_width = 2.0;
        g.dispersion_stages = 4.0;
        g.dispersion_coeff = 0.3;
        g.brightness = 0.6;
        g.body_type = 1.0;
        g.sympathetic_mix = 0.2;
        g
    }

    fn find_string_for_note(&self, note: u8) -> Option<usize> {
        self.strings.iter().position(|s| s.active && s.note == note)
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

impl Instrument for KsGuitar {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let idx = self.find_free_string();
        let sr = self.sample_rate;
        let fb = self.feedback;
        let ks = 0.5 + 0.1 * self.brightness;
        self.strings[idx].pluck(
            note,
            velocity,
            sr,
            fb,
            ks,
            self.brightness,
            self.pluck_pos,
            self.pick_width,
            self.dispersion_stages as usize,
            self.dispersion_coeff,
        );

        let base_freq = midi_to_freq(note);
        let burst_scale = ((base_freq - BODY_BURST_MIN_FREQ)
            / (BODY_BURST_FULL_FREQ - BODY_BURST_MIN_FREQ))
            .clamp(0.05, 1.0);
        self.body_excitation =
            (self.body_excitation + velocity * BODY_EXCITATION_VEL_SCALE * burst_scale)
                .min(BODY_EXCITATION_MAX);

        let body_excite_coeff =
            (BODY_EXCITE_LPF_MULT * base_freq * std::f32::consts::PI / self.sample_rate)
                .clamp(0.05, 0.95);
        self.body_excite_lpf = OnePole::new(body_excite_coeff);
    }

    fn note_off(&mut self, note: u8) {
        if let Some(idx) = self.find_string_for_note(note) {
            self.strings[idx].mute();
        }
    }

    fn process(&mut self) -> f32 {
        if !self.strum_queue.is_empty() {
            let counter = self.strum_counter;
            let mut to_trigger: [(u8, f32); 6] = [(0, 0.0); 6];
            let mut trigger_count = 0;
            for &(note, vel, delay) in &self.strum_queue {
                if delay == counter && trigger_count < 6 {
                    to_trigger[trigger_count] = (note, vel);
                    trigger_count += 1;
                }
            }
            for &(note, vel) in &to_trigger[..trigger_count] {
                self.note_on(note, vel);
            }
            self.strum_counter += 1;
            self.strum_queue.retain(|&(_, _, delay)| delay > self.strum_counter - 1);
        }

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

        if self.sympathetic_mix > 0.001 {
            for i in 0..MAX_VOICES {
                self.string_coupler.set_active(i, self.strings[i].active);
            }
            string_mix += self.string_coupler.process_one(string_mix);
        }

        let dry = string_mix * self.output_gain;

        if self.body_mix > 0.001 {
            let burst = if self.body_excitation > BODY_EXCITATION_THRESHOLD {
                let noise = self.body_excite_lpf.process(self.body_noise.white())
                    * self.body_excitation;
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
        "KS Guitar"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.body.set_sample_rate(rate);
        self.string_coupler.update_sample_rate(rate);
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
                min: 0.990, max: 0.9999, default: 0.9998, value: self.feedback,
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
            ParamDescriptor {
                id: "pluck_pos", name: "Pluck Position",
                min: 0.01, max: 0.99, default: 0.14, value: self.pluck_pos,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "pick_width", name: "Pick Width",
                min: 0.5, max: 25.0, default: 2.0, value: self.pick_width,
                unit: "mm", step: 0.5,
            },
            ParamDescriptor {
                id: "dispersion_stages", name: "Dispersion",
                min: 0.0, max: 16.0, default: 0.0, value: self.dispersion_stages,
                unit: "", step: 1.0,
            },
            ParamDescriptor {
                id: "sympathetic_mix", name: "Sympathetic Mix",
                min: 0.0, max: 1.0, default: 0.15, value: self.sympathetic_mix,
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
            "pitch_bend" => self.pitch_bend = value.clamp(-12.0, 12.0),
            "vibrato_rate" => self.vibrato_rate = value.clamp(0.0, 10.0),
            "vibrato_depth" => self.vibrato_depth = value.clamp(0.0, 100.0),
            "pluck_pos" => self.pluck_pos = value.clamp(0.01, 0.99),
            "pick_width" => self.pick_width = value.clamp(0.5, 25.0),
            "dispersion_stages" => self.dispersion_stages = value.clamp(0.0, 16.0),
            "dispersion_coeff" => self.dispersion_coeff = value.clamp(-0.99, 0.99),
            "sympathetic_mix" => {
                self.sympathetic_mix = value.clamp(0.0, 1.0);
                self.string_coupler.set_param("mix", self.sympathetic_mix);
            }
            "body_type" => {
                self.body_type = value;
                if value < 0.5 {
                    self.body = ModalBank::classical_guitar(self.sample_rate);
                } else {
                    self.body = ModalBank::dreadnought(self.sample_rate);
                }
            }
            _ => return Err(format!("Unknown ks_guitar param: '{}'", id)),
        }
        Ok(())
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "output_gain" => Some(self.output_gain),
            "feedback" => Some(self.feedback),
            "brightness" => Some(self.brightness),
            "body_mix" => Some(self.body_mix),
            "pitch_bend" => Some(self.pitch_bend),
            "vibrato_rate" => Some(self.vibrato_rate),
            "vibrato_depth" => Some(self.vibrato_depth),
            "pluck_pos" => Some(self.pluck_pos),
            "pick_width" => Some(self.pick_width),
            "dispersion_stages" => Some(self.dispersion_stages),
            "dispersion_coeff" => Some(self.dispersion_coeff),
            "sympathetic_mix" => Some(self.sympathetic_mix),
            "body_type" => Some(self.body_type),
            _ => None,
        }
    }
}
