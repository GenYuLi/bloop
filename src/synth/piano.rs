use crate::dsp::delay_line::DelayLine;
use crate::dsp::filter::{BiquadFilter, FilterType, OnePole};
use crate::dsp::graph::node::DspNode;
use crate::dsp::graph::nodes::modal::ModalBank;
use crate::dsp::graph::nodes::processors::DispersionAllpass;
use crate::dsp::noise::NoiseGen;
use crate::synth::instrument::{midi_to_freq, Instrument, ParamDescriptor};

const MAX_VOICES: usize = 16;

/// Fraction of dry string signal continuously fed to soundboard resonator.
const BRIDGE_COUPLING: f32 = 0.03;

/// Waveguide feedback coefficient. Close to 1.0 for long sustain.
/// 0.99997^44100 ≈ 0.267 → about 3s to -12dB.
const STRING_FEEDBACK: f32 = 0.99997;

/// Bridge impedance ratio Z_bridge / Z_string.
/// Higher = less coupling = longer sustain. Real piano soundboard impedance
/// is ~500–5000 kg/s vs string impedance ~1–2 kg/s → ratio 500–2000.
/// Lower values (200–500) give more pronounced dual-decay beating.
/// Ref: Fletcher & Rossing 1998 §12.6.
const BRIDGE_IMPEDANCE_RATIO: f32 = 800.0;

/// Soft saturation factor applied to the Piano OUTPUT (not inside KS loop).
/// Inside the loop it would compound and kill sustain.
/// Applied on output only, it smooths harsh peaks without affecting decay.
const SOFT_CLIP_AMOUNT: f32 = 0.15;

/// Base excitation amplitude multiplier.
const EXCITATION_AMPLITUDE: f32 = 2.8;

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

    /// Number of dispersion allpass stages.
    fn dispersion_stages(self) -> usize {
        match self {
            Register::Bass => 4,
            Register::Tenor => 4,
            Register::Mid => 3,
            Register::Treble => 2,
        }
    }

    /// Dispersion allpass coefficient. Tight range: -0.28 → -0.18.
    fn dispersion_coeff(self) -> f32 {
        match self {
            Register::Bass => -0.28,
            Register::Tenor => -0.24,
            Register::Mid => -0.21,
            Register::Treble => -0.18,
        }
    }

    /// Loss coefficient for OnePole: higher = faster high-frequency decay.
    /// Reduced from previous values to preserve brightness in sustain.
    fn loss_coeff(self) -> f32 {
        match self {
            Register::Bass => 0.06,
            Register::Tenor => 0.07,
            Register::Mid => 0.08,
            Register::Treble => 0.12,
        }
    }

    /// Strike position as fraction of string length (~1/8).
    fn strike_position(self) -> f32 {
        match self {
            Register::Bass => 0.12,
            Register::Tenor => 0.12,
            Register::Mid => 0.125,
            Register::Treble => 0.13,
        }
    }

    /// Hammer LP cutoff offset added to velocity-based cutoff.
    fn hammer_cutoff_offset(self) -> f32 {
        match self {
            Register::Bass => 0.0,
            Register::Tenor => 300.0,
            Register::Mid => 600.0,
            Register::Treble => 1500.0,
        }
    }
}

// ---------------------------------------------------------------------------
// Commuted excitation with harmonic series
// ---------------------------------------------------------------------------

/// Hammer noise burst duration as fraction of delay line length.
/// Simulates the brief broadband impact of felt hitting steel.
const HAMMER_NOISE_FRACTION: f32 = 0.08;

/// Hammer noise amplitude relative to harmonic content.
/// Too high → knock sound; too low → no attack character.
const HAMMER_NOISE_MIX: f32 = 0.25;

/// Compute excitation using commuted synthesis with harmonic series fill
/// plus a shaped noise burst for hammer impact transient.
///
/// Velocity-dependent timbre via three mechanisms:
/// 1. Spectral tilt: ff → brighter (more high harmonics)
/// 2. Hammer LP filter: shapes the noise burst bandwidth
/// 3. Noise burst: gives percussive attack character
fn compute_excitation(
    delay_line: &mut DelayLine,
    velocity: f32,
    register: Register,
    hammer_hardness: f32,
    sample_rate: f32,
    rng: &mut NoiseGen,
) {
    let len = delay_line.length();

    // --- Hammer LP filter: velocity-dependent brightness ---
    let vel_sq = velocity * velocity;
    let base_cutoff = 3000.0 + vel_sq * 12000.0 + register.hammer_cutoff_offset();
    let hardness_scale = 0.7 + hammer_hardness * 0.6;
    let hammer_cutoff = base_cutoff * hardness_scale;
    let mut hammer_lp =
        BiquadFilter::new(FilterType::LowPass, hammer_cutoff, 0.707, sample_rate);

    let target_amplitude = velocity * EXCITATION_AMPLITUDE;

    // --- Harmonic excitation with velocity-shaped spectrum ---
    let strike_frac = register.strike_position();
    let two_pi = 2.0 * std::f32::consts::PI;

    let fundamental = sample_rate / len as f32;
    let max_harmonics = ((sample_rate * 0.45) / fundamental) as usize;
    let num_harmonics = max_harmonics.min(24).max(1);

    // Spectral tilt: pp=dark, ff=bright. Lower exponent = brighter.
    let register_offset = match register {
        Register::Bass => 0.0,
        Register::Tenor => 0.1,
        Register::Mid => 0.15,
        Register::Treble => 0.5,
    };
    let spectral_exponent = 1.0 - velocity * 0.45 + register_offset;

    // Two-pass: compute waveform, normalize.
    let mut buf = vec![0.0f32; len];
    let mut peak = 0.0f32;

    for i in 0..len {
        let phase = i as f32 / len as f32;
        let mut harmonic_sum = 0.0f32;
        for n in 1..=num_harmonics {
            let rolloff = 1.0 / (n as f32).powf(spectral_exponent);
            let strike_filter =
                (std::f32::consts::PI * n as f32 * strike_frac).sin().abs();
            harmonic_sum +=
                rolloff * strike_filter * (two_pi * n as f32 * phase).sin();
        }
        buf[i] = harmonic_sum;
        let abs_val = harmonic_sum.abs();
        if abs_val > peak {
            peak = abs_val;
        }
    }

    let scale = if peak > 0.001 {
        target_amplitude / peak
    } else {
        target_amplitude
    };

    // --- Add shaped noise burst for hammer impact transient ---
    let noise_len = ((len as f32 * HAMMER_NOISE_FRACTION) as usize).max(4);
    let noise_amp = target_amplitude * HAMMER_NOISE_MIX * (0.5 + velocity * 0.5);
    for i in 0..noise_len {
        // Half-sine envelope so it fades smoothly
        let env = (std::f32::consts::PI * i as f32 / noise_len as f32).sin();
        let noise = rng.white() * noise_amp * env;
        // LP filter shapes the noise bandwidth by velocity/hardness
        let filtered_noise = hammer_lp.process(noise);
        buf[i % len] += filtered_noise;
    }

    delay_line.clear();
    for i in 0..len {
        delay_line.add_at(i, buf[i] * scale);
    }
}

// ---------------------------------------------------------------------------
// Soft saturation helper
// ---------------------------------------------------------------------------

/// Soft clipper: x / (1 + |x| * amount).
#[inline]
fn soft_saturate(x: f32, amount: f32) -> f32 {
    x / (1.0 + x.abs() * amount)
}

// ---------------------------------------------------------------------------
// PianoString — waveguide with commuted excitation
// ---------------------------------------------------------------------------

struct PianoString {
    delay_line: DelayLine,
    loss_filter: OnePole,
    dispersion: DispersionAllpass,
    active: bool,
    sample_count: u64,
}

impl PianoString {
    fn new(sample_rate: f32) -> Self {
        Self {
            delay_line: DelayLine::new((sample_rate / 27.5) as usize),
            loss_filter: OnePole::new(0.05),
            dispersion: DispersionAllpass::new(0, 0.5),
            active: false,
            sample_count: 0,
        }
    }

    fn strike(
        &mut self,
        freq: f32,
        velocity: f32,
        register: Register,
        sample_rate: f32,
        hammer_hardness: f32,
        rng: &mut NoiseGen,
    ) {
        self.delay_line = DelayLine::for_frequency(freq, sample_rate);
        self.dispersion = DispersionAllpass::new(
            register.dispersion_stages(),
            register.dispersion_coeff(),
        );
        self.loss_filter = OnePole::new(register.loss_coeff());

        compute_excitation(
            &mut self.delay_line,
            velocity,
            register,
            hammer_hardness,
            sample_rate,
            rng,
        );

        self.active = true;
        self.sample_count = 0;
    }

    /// Phase 1: Read bridge-end output from the delay line.
    /// Call for all strings first, then apply scattering, then process_write.
    #[inline]
    fn process_read(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        self.delay_line.read()
    }

    /// Phase 2: Write scattered value back through dispersion + loss filter.
    #[inline]
    fn process_write(&mut self, scattered: f32) {
        if !self.active {
            return;
        }

        // Dispersion allpass for inharmonicity
        let mut dispersed_out = [0.0f32];
        self.dispersion
            .process_sample(&[scattered], &mut dispersed_out);
        let dispersed = dispersed_out[0];

        // Frequency-dependent loss
        let filtered = self.loss_filter.process(dispersed);

        self.delay_line.write(filtered * STRING_FEEDBACK);

        self.sample_count += 1;

        if self.sample_count > 8000 && scattered.abs() < 0.000005 {
            self.active = false;
        }
    }

    fn damp(&mut self) {
        self.loss_filter.set_coeff(0.7);
    }
}

// ---------------------------------------------------------------------------
// PianoKey — 1-3 unison strings coupled via bridge scattering matrix
// ---------------------------------------------------------------------------

struct PianoKey {
    strings: [PianoString; 3],
    string_count: u8,
    note: u8,
    active: bool,
    damped: bool,
}

impl PianoKey {
    fn new(sample_rate: f32) -> Self {
        Self {
            strings: std::array::from_fn(|_| PianoString::new(sample_rate)),
            string_count: 3,
            note: 0,
            active: false,
            damped: true,
        }
    }

    fn strike(
        &mut self,
        note: u8,
        velocity: f32,
        sample_rate: f32,
        hammer_hardness: f32,
    ) {
        let register = Register::from_note(note);
        let base_freq = midi_to_freq(note);
        self.string_count = register.string_count() as u8;

        let detune_cents = [-1.5, 0.0, 1.5];
        let mut rng = NoiseGen::new(note as u32 * 7919 + (velocity * 1000.0) as u32);

        for i in 0..self.string_count as usize {
            let freq = base_freq * 2.0f32.powf(detune_cents[i] / 1200.0);
            self.strings[i].strike(
                freq, velocity, register, sample_rate, hammer_hardness, &mut rng,
            );
        }

        self.note = note;
        self.active = true;
        self.damped = false;
    }

    /// Scattering coefficient: 2 / (N + Z_bridge_ratio).
    /// For identical strings with normalized impedance.
    #[inline]
    fn scatter_coeff(count: u8) -> f32 {
        2.0 / (count as f32 + BRIDGE_IMPEDANCE_RATIO)
    }

    #[inline]
    fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        let count = self.string_count as usize;

        // Phase 1: Read bridge-end output from all strings
        let mut bridge_in = [0.0f32; 3];
        let mut any_active = false;
        for i in 0..count {
            bridge_in[i] = self.strings[i].process_read();
            if self.strings[i].active {
                any_active = true;
            }
        }

        if !any_active {
            self.active = false;
            return 0.0;
        }

        // Bridge force = sum of incoming waves (soundboard driving force)
        let bridge_sum: f32 = bridge_in[..count].iter().sum();

        // Phase 2: Apply scattering matrix and write back
        // S·in[i] = in[i] − (2/(N+Z_ratio)) · sum(in)
        // Couples strings through the bridge → dual-decay envelope.
        if count > 1 {
            let sc = Self::scatter_coeff(self.string_count);
            let coupling_term = sc * bridge_sum;
            for i in 0..count {
                let scattered = bridge_in[i] - coupling_term;
                self.strings[i].process_write(scattered);
            }
        } else {
            // Single string (bass): no scattering
            self.strings[0].process_write(bridge_in[0]);
        }

        bridge_sum / (count as f32).sqrt()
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

// ---------------------------------------------------------------------------
// Piano
// ---------------------------------------------------------------------------

/// Commuted Waveguide Piano with coupled unison strings.
///
/// Key features:
/// - Harmonic excitation with velocity-dependent spectral tilt
/// - Bridge scattering matrix couples unison strings (Weinreich 1977)
///   producing the characteristic dual-decay envelope
/// - DispersionAllpass for inharmonicity
/// - ModalBank soundboard resonance
pub struct Piano {
    voices: [PianoKey; MAX_VOICES],
    body: ModalBank,
    sample_rate: f32,
    sustain_pedal: bool,
    sustained_notes: Vec<u8>,
    pub output_gain: f32,
    pub brightness: f32,
    /// Hammer hardness: 0.0 (soft felt) → 1.0 (hard felt).
    pub hammer_hardness: f32,
    /// Soundboard resonance mix amount.
    pub soundboard_mix: f32,
}

impl Piano {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            voices: std::array::from_fn(|_| PianoKey::new(sample_rate)),
            body: ModalBank::piano_soundboard(sample_rate),
            sample_rate,
            sustain_pedal: false,
            sustained_notes: Vec::new(),
            output_gain: 1.0,
            brightness: 0.5,
            hammer_hardness: 0.5,
            soundboard_mix: 0.15,
        }
    }

    fn find_voice_for_note(&self, note: u8) -> Option<usize> {
        self.voices
            .iter()
            .position(|v| v.active && v.note == note)
    }

    fn allocate_voice(&mut self, note: u8) -> usize {
        if let Some(idx) = self.find_voice_for_note(note) {
            return idx;
        }
        if let Some(idx) = self.voices.iter().position(|v| !v.active) {
            return idx;
        }
        self.voices
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| {
                a.strings[0].sample_count.cmp(&b.strings[0].sample_count)
            })
            .map(|(i, _)| i)
            .unwrap_or(0)
    }
}

impl Instrument for Piano {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let sr = self.sample_rate;
        let hardness = self.hammer_hardness;
        let idx = self.allocate_voice(note);
        self.voices[idx].strike(note, velocity, sr, hardness);
    }

    fn note_off(&mut self, note: u8) {
        if self.sustain_pedal {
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
        let mut sum = 0.0;
        for voice in &mut self.voices {
            sum += voice.process();
        }

        // Soundboard resonance — driven by string signal through bridge
        let body_input = sum * BRIDGE_COUPLING;
        let body_out = self.body.process_one(body_input);

        // Soft saturation on output
        let raw = (sum + body_out * self.soundboard_mix) * self.output_gain;
        soft_saturate(raw, SOFT_CLIP_AMOUNT)
    }

    fn name(&self) -> &str {
        "Piano"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.body.set_sample_rate(rate);
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        vec![
            ParamDescriptor {
                id: "output_gain", name: "Output Gain",
                min: 0.1, max: 1.5, default: 1.0, value: self.output_gain,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "brightness", name: "Brightness",
                min: 0.0, max: 1.0, default: 0.5, value: self.brightness,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "hammer_hardness", name: "Hammer Hardness",
                min: 0.0, max: 1.0, default: 0.5, value: self.hammer_hardness,
                unit: "", step: 0.01,
            },
            ParamDescriptor {
                id: "soundboard_mix", name: "Soundboard Mix",
                min: 0.0, max: 1.0, default: 0.15, value: self.soundboard_mix,
                unit: "", step: 0.01,
            },
        ]
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            "output_gain" => self.output_gain = value.clamp(0.1, 1.5),
            "brightness" => self.brightness = value.clamp(0.0, 1.0),
            "hammer_hardness" => self.hammer_hardness = value.clamp(0.0, 1.0),
            "soundboard_mix" => self.soundboard_mix = value.clamp(0.0, 1.0),
            _ => return Err(format!("Unknown piano param: '{}'", id)),
        }
        Ok(())
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "output_gain" => Some(self.output_gain),
            "brightness" => Some(self.brightness),
            "hammer_hardness" => Some(self.hammer_hardness),
            "soundboard_mix" => Some(self.soundboard_mix),
            _ => None,
        }
    }
}
