use crate::dsp::filter::OnePole;
use crate::dsp::graph::node::DspNode;
use crate::dsp::graph::nodes::modal::ModalBank;
use crate::dsp::graph::nodes::string_coupler::StringCoupler;
use crate::dsp::noise::NoiseGen;
use crate::synth::instrument::{midi_to_freq, Instrument, ParamDescriptor};

/// Body excitation burst decay rate.
/// One e-folding (decay to 37%) in ~80ms: e^(-1/(0.08*44100)) ≈ 0.999717.
/// Effectively silent (<1%) after ~370ms.
const BODY_EXCITATION_DECAY: f32 = 0.999_717;
/// How much of note velocity feeds the body excitation burst.
/// Reduced from 0.35: analysis showed the burst was dominating H1 frequency
/// content and masking the KS string's long sustain (T60 appeared ~0.22s
/// instead of the physical 3-7s). Body should color, not dominate.
const BODY_EXCITATION_VEL_SCALE: f32 = 0.14;
/// Maximum accumulated body excitation (clamps chord stacking)
const BODY_EXCITATION_MAX: f32 = 1.5;
/// Below this threshold, body excitation is considered silent
const BODY_EXCITATION_THRESHOLD: f32 = 0.0001;
/// Fraction of dry string signal continuously fed to body resonator.
/// Real guitar bridges couple ~5-15% of string energy to soundboard.
const STRING_BODY_COUPLING: f32 = 0.12;
/// Frequency at which body burst reaches 100% amplitude.
/// Below this, burst is scaled down so low-note body modes (95–2100 Hz)
/// don't produce an out-of-tune click relative to the string fundamental.
const BODY_BURST_FULL_FREQ: f32 = 200.0;
/// Lowest frequency that gets any body burst (scales linearly up to FULL_FREQ).
const BODY_BURST_MIN_FREQ: f32 = 55.0;
/// Body excitation LPF cutoff multiplier: cutoff = base_freq × this factor.
/// Keeps burst energy below 4×f0, preventing out-of-tune high-freq click on low strings.
const BODY_EXCITE_LPF_MULT: f32 = 4.0;

const MAX_VOICES: usize = 6;

// ---------------------------------------------------------------------------
// Modal string synthesis constants (Woodhouse 2004)
// ---------------------------------------------------------------------------

/// Number of decaying sinusoidal oscillators per string voice.
/// 16 harmonics covers all audible content for E2–E5 guitar range.
const NUM_HARMONICS: usize = 16;

/// T60 of the fundamental (H1) at A4 = 440 Hz reference pitch (seconds).
/// Calibrated to match Woodhouse 2004 measurements and KS v9 C4 T60 = 5.3s.
const T60_H1_BASE_SECS: f32 = 2.2;

/// Frequency scaling exponent for T60: T60_H1 ∝ (440/f0)^this.
/// Lower strings decay slower; 0.40 fits E2–A5 data from Woodhouse 2004.
const T60_FREQ_EXPONENT: f32 = 0.40;

/// Base harmonic T60 exponent at brightness = 0.5 (neutral):
///   T60_n = T60_1 / n^this
/// Value 1.40 fits Woodhouse 2004 classical guitar decay curves.
/// Gives A2: H2 ≈ 2.9s, H3 ≈ 1.6s, H4 ≈ 1.1s (vs KS where H2≈H1).
const T60_HARMONIC_EXP_BASE: f32 = 1.40;

/// How much brightness shifts the harmonic T60 exponent.
/// brightness=0 → harmonics decay faster (darker); brightness=1 → slower (brighter).
const T60_HARMONIC_BRIGHTNESS_SCALE: f32 = 0.40;

/// Maps feedback param [0.990, 0.9999] to T60 scale [0.1, 2.0].
/// feedback=0.9997 (default) → scale ≈ 1.97, giving C4 T60_H1 ≈ 5.4s.
const FEEDBACK_SCALE_MIN: f32 = 0.1;
const FEEDBACK_SCALE_RANGE: f32 = 1.9;
const FEEDBACK_PARAM_MIN: f32 = 0.990;
const FEEDBACK_PARAM_RANGE: f32 = 0.0099; // 0.9999 - 0.990

/// Maximum inharmonicity coefficient B (maps dispersion_stages × coeff → B).
/// B=0: perfect harmonics (nylon); B=0.001: mild inharmonicity (steel).
const INHARMONICITY_MAX: f32 = 0.001;

/// Phasor renormalization interval (samples). Corrects floating-point drift
/// in the rotating phasor over long sustained notes.
const RENORM_INTERVAL: u32 = 2048;

/// Amplitude below which an oscillator is treated as silent.
const SILENCE_THRESHOLD: f32 = 1e-7;

/// T60 for note_off muting: 60ms fast decay (palm mute / finger damp).
const MUTE_T60_SECS: f32 = 0.06;

/// A4 reference frequency.
const A4_HZ: f32 = 440.0;

// ---------------------------------------------------------------------------
// Modal oscillator: decaying sinusoid via phasor rotation (no sin() per sample)
// ---------------------------------------------------------------------------

/// Single decaying sinusoidal oscillator.
///
/// Uses complex phasor rotation instead of per-sample sin() for efficiency:
///   output[n] = amplitude × phasor_s[n]
///   (phasor_c[n+1], phasor_s[n+1]) = rotate(phasor_c[n], phasor_s[n]) by ω
///
/// Cost: 4 MACs + 1 multiply per sample vs ~20 ns for sin().
/// amplitude decays as amplitude *= decay_coeff each sample.
struct ModalOscillator {
    /// sin(2π × freq / sample_rate) — rotation angle per sample
    sin_inc: f32,
    /// cos(2π × freq / sample_rate)
    cos_inc: f32,
    /// Current phasor sin component (= sin of current accumulated phase)
    phasor_s: f32,
    /// Current phasor cos component (= cos of current accumulated phase)
    phasor_c: f32,
    /// Current amplitude (decays exponentially each sample)
    amplitude: f32,
    /// Per-sample amplitude decay: e^(-ln1000 / (T60 × sample_rate))
    decay_coeff: f32,
}

impl ModalOscillator {
    fn silent() -> Self {
        Self { sin_inc: 0.0, cos_inc: 1.0, phasor_s: 0.0, phasor_c: 1.0,
               amplitude: 0.0, decay_coeff: 1.0 }
    }

    /// Configure for a harmonic at freq_hz with given amplitude and T60.
    /// Starts at cosine phase (phasor_s=0) so output builds from zero —
    /// matching a plucked string starting from rest position.
    fn set(&mut self, freq_hz: f32, amplitude: f32, t60_secs: f32, sample_rate: f32) {
        let phase_inc = std::f32::consts::TAU * freq_hz / sample_rate;
        self.sin_inc = phase_inc.sin();
        self.cos_inc = phase_inc.cos();
        self.phasor_s = 0.0;
        self.phasor_c = 1.0;
        self.amplitude = amplitude;
        // -60 dB in T60 seconds: decay = e^(-ln1000 / (T60 × sr))
        self.decay_coeff = (-6.907_755 / (t60_secs * sample_rate)).exp();
    }

    /// Set fast-decay mode for note_off (mute).
    fn mute(&mut self, t60_secs: f32, sample_rate: f32) {
        self.decay_coeff = (-6.907_755 / (t60_secs * sample_rate)).exp();
    }

    /// Renormalize phasor to unit magnitude. Corrects floating-point drift.
    fn renorm(&mut self) {
        let mag_sq = self.phasor_s * self.phasor_s + self.phasor_c * self.phasor_c;
        if (mag_sq - 1.0).abs() > 0.001 {
            let inv_mag = 1.0 / mag_sq.sqrt();
            self.phasor_s *= inv_mag;
            self.phasor_c *= inv_mag;
        }
    }

    #[inline]
    fn process(&mut self) -> f32 {
        let out = self.amplitude * self.phasor_s;
        // Complex multiply: rotate phasor by (cos_inc + j·sin_inc)
        let new_s = self.sin_inc * self.phasor_c + self.cos_inc * self.phasor_s;
        let new_c = self.cos_inc * self.phasor_c - self.sin_inc * self.phasor_s;
        self.phasor_s = new_s;
        self.phasor_c = new_c;
        self.amplitude *= self.decay_coeff;
        out
    }
}

// ---------------------------------------------------------------------------
// Modal string: sum of NUM_HARMONICS independently decaying sinusoids
// ---------------------------------------------------------------------------

/// A single guitar string modeled as independently decaying harmonic modes.
///
/// Physics basis (Woodhouse 2004 "On the Synthesis of Guitar Plucks"):
///   - Harmonic n frequency: n × f0 × √(1 + B·n²)  (B = inharmonicity)
///   - Harmonic n amplitude: |sin(n·π·pluck_pos)| / n  (Chaigne 1992)
///   - Harmonic n T60:       T60_H1 / n^exponent        (Woodhouse 2004)
///
/// This reproduces the characteristic acoustic guitar "bloom": high harmonics
/// fade first (H5 gone in ~1s on A2), leaving a sustained pure fundamental.
/// KS delay lines cannot achieve this for low strings (H1/H2 decay identically).
struct ModalString {
    oscillators: [ModalOscillator; NUM_HARMONICS],
    note: u8,
    pub active: bool,
    sample_rate: f32,
    renorm_counter: u32,
    /// Sample counter for voice-stealing (steal oldest active voice).
    samples_played: u64,
}

impl ModalString {
    fn new(sample_rate: f32) -> Self {
        Self {
            oscillators: std::array::from_fn(|_| ModalOscillator::silent()),
            note: 0,
            active: false,
            sample_rate,
            renorm_counter: 0,
            samples_played: 0,
        }
    }

    fn pluck(
        &mut self,
        note: u8,
        velocity: f32,
        sample_rate: f32,
        t60_scale: f32,
        brightness: f32,
        pluck_pos: f32,
        inharmonicity_b: f32,
    ) {
        let f0 = midi_to_freq(note);
        let nyquist = sample_rate * 0.5;

        // T60 of fundamental: lower pitch → longer sustain (Woodhouse 2004)
        let t60_h1 = T60_H1_BASE_SECS
            * (A4_HZ / f0).powf(T60_FREQ_EXPONENT)
            * t60_scale;

        // Harmonic decay exponent: brightness shifts how fast harmonics fade
        let t60_exp = T60_HARMONIC_EXP_BASE
            - T60_HARMONIC_BRIGHTNESS_SCALE * (brightness - 0.5);

        // Amplitude per harmonic from pluck position (Chaigne 1992):
        //   A_n = |sin(n·π·pluck_pos)| / n
        // Plus brightness tilt: positive exponent boosts high harmonics.
        let bright_amp_exp = 0.15 * brightness - 0.075; // [-0.075, 0.075]
        let mut raw_amps = [0.0f32; NUM_HARMONICS];
        let mut amp_sq_sum = 0.0f32;
        for i in 0..NUM_HARMONICS {
            let n = (i + 1) as f32;
            let fn_hz = n * f0 * (1.0 + inharmonicity_b * n * n).sqrt();
            if fn_hz >= nyquist { break; }
            let base = (n * std::f32::consts::PI * pluck_pos).sin().abs() / n;
            raw_amps[i] = base * n.powf(bright_amp_exp);
            amp_sq_sum += raw_amps[i] * raw_amps[i];
        }
        // Normalize so RMS amplitude equals velocity
        let amp_norm = if amp_sq_sum > 1e-10 { velocity / amp_sq_sum.sqrt() } else { velocity };

        // Initialize each oscillator
        for i in 0..NUM_HARMONICS {
            let n = (i + 1) as f32;
            let fn_hz = n * f0 * (1.0 + inharmonicity_b * n * n).sqrt();
            if fn_hz >= nyquist || raw_amps[i] < 1e-10 {
                self.oscillators[i] = ModalOscillator::silent();
                continue;
            }
            let t60_n = (t60_h1 / n.powf(t60_exp)).max(0.01);
            self.oscillators[i].set(fn_hz, raw_amps[i] * amp_norm, t60_n, sample_rate);
        }

        self.note = note;
        self.active = true;
        self.sample_rate = sample_rate;
        self.renorm_counter = 0;
        self.samples_played = 0;
    }

    #[inline]
    fn process_one(&mut self) -> f32 {
        if !self.active { return 0.0; }

        let mut out = 0.0f32;
        for osc in &mut self.oscillators {
            out += osc.process();
        }

        self.samples_played += 1;
        self.renorm_counter += 1;
        if self.renorm_counter >= RENORM_INTERVAL {
            self.renorm_counter = 0;
            for osc in &mut self.oscillators {
                osc.renorm();
            }
        }

        if self.oscillators.iter().all(|o| o.amplitude < SILENCE_THRESHOLD) {
            self.active = false;
        }
        out
    }

    fn mute(&mut self) {
        let sr = self.sample_rate;
        for osc in &mut self.oscillators {
            osc.mute(MUTE_T60_SECS, sr);
        }
    }
}

/// Acoustic guitar synthesizer using modal string synthesis + ModalBank body.
///
/// Each of the 6 voices uses modal synthesis (Woodhouse 2004):
///   16 independently decaying sinusoidal harmonics with per-harmonic T60.
/// This gives the characteristic acoustic guitar "bloom" where high harmonics
/// fade first, impossible to achieve with KS delay lines on low strings.
///
/// Mixed string output feeds a ModalBank body resonator for acoustic coloring.
pub struct AcousticGuitar {
    strings: [ModalString; MAX_VOICES],
    body: ModalBank,
    string_coupler: StringCoupler,
    sample_rate: f32,
    strum_queue: Vec<(u8, f32, u32)>,
    strum_counter: u32,

    // Parameters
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
    pub body_type: f32, // 0 = classical, 1 = dreadnought
    pub sympathetic_mix: f32,

    vibrato_phase: f32,

    // Body transient excitation: simulates the broadband pluck impulse transmitted
    // through the bridge to the body — what gives acoustic guitars their "knock"
    body_excitation: f32,
    body_noise: NoiseGen,
    /// Low-pass filter on body excitation burst, tuned to 4×f0 each note_on.
    /// Prevents high-freq click on low strings: body modes (95–2100 Hz) don't
    /// align with low fundamentals, so an unfiltered broadband burst sounds harsh.
    body_excite_lpf: OnePole,
}

impl AcousticGuitar {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            strings: std::array::from_fn(|_| ModalString::new(sample_rate)),
            body: ModalBank::classical_guitar(sample_rate),
            string_coupler: StringCoupler::new(sample_rate),
            sample_rate,
            strum_queue: Vec::new(),
            strum_counter: 0,
            body_mix: 1.0,
            output_gain: 0.5,
            feedback: 0.9997,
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
            body_excite_lpf: OnePole::new(0.1), // default; reset on each note_on
        }
    }

    /// Classical guitar preset: nylon strings, no dispersion, warm body
    pub fn classical(sample_rate: f32) -> Self {
        let mut g = Self::new(sample_rate);
        g.body = ModalBank::classical_guitar(sample_rate);
        g.pluck_pos = 0.17; // over soundhole
        g.pick_width = 8.0;  // finger, not pick
        g.dispersion_stages = 0.0;
        g.brightness = 0.35;
        g.body_type = 0.0;
        g.sympathetic_mix = 0.12; // nylon strings resonate less
        g
    }

    /// Steel-string dreadnought preset: bright, with inharmonicity
    pub fn steel_string(sample_rate: f32) -> Self {
        let mut g = Self::new(sample_rate);
        g.body = ModalBank::dreadnought(sample_rate);
        g.pluck_pos = 0.14;
        g.pick_width = 2.0;
        g.dispersion_stages = 4.0;
        g.dispersion_coeff = 0.3;
        g.brightness = 0.6;
        g.body_type = 1.0;
        g.sympathetic_mix = 0.2; // steel strings resonate more
        g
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
            .max_by_key(|(_, s)| s.samples_played)
            .map(|(i, _)| i)
            .unwrap_or(0)
    }
}

impl Instrument for AcousticGuitar {
    fn note_on(&mut self, note: u8, velocity: f32) {
        let idx = self.find_free_string();
        let sr = self.sample_rate;
        // Map feedback param [0.990, 0.9999] → T60 scale [0.1, 2.0]
        let t60_scale = FEEDBACK_SCALE_MIN
            + FEEDBACK_SCALE_RANGE
                * ((self.feedback - FEEDBACK_PARAM_MIN) / FEEDBACK_PARAM_RANGE).clamp(0.0, 1.0);
        // Map dispersion params → string inharmonicity coefficient B
        // B=0: pure harmonic (classical nylon); B~0.001: steel-string
        let inharmonicity_b =
            (self.dispersion_stages / 16.0) * self.dispersion_coeff.abs() * INHARMONICITY_MAX;
        self.strings[idx].pluck(
            note,
            velocity,
            sr,
            t60_scale,
            self.brightness,
            self.pluck_pos,
            inharmonicity_b,
        );
        // Note-proportional body burst: low strings produce less body knock
        // because body modes (95–2100 Hz) don't align with low fundamentals.
        let base_freq = midi_to_freq(note);
        let burst_scale = ((base_freq - BODY_BURST_MIN_FREQ)
            / (BODY_BURST_FULL_FREQ - BODY_BURST_MIN_FREQ))
            .clamp(0.05, 1.0);
        self.body_excitation =
            (self.body_excitation + velocity * BODY_EXCITATION_VEL_SCALE * burst_scale)
                .min(BODY_EXCITATION_MAX);

        // Body excitation LPF: limit burst spectrum to ~4×f0 so excited body modes
        // are near-harmonic to the string pitch. Without this, low strings (A2: 110 Hz)
        // drive body modes at 200–2100 Hz, producing an out-of-tune "click" transient.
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
        // Process strum queue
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
            self.strum_queue
                .retain(|&(_, _, delay)| delay > self.strum_counter - 1);
        }

        // Vibrato LFO (tracked but not yet applied to modal oscillator phases — TODO)
        self.vibrato_phase +=
            2.0 * std::f32::consts::PI * self.vibrato_rate / self.sample_rate;
        if self.vibrato_phase >= 2.0 * std::f32::consts::PI {
            self.vibrato_phase -= 2.0 * std::f32::consts::PI;
        }

        // Process all modal strings
        let mut string_mix = 0.0;
        for string in &mut self.strings {
            string_mix += string.process_one();
        }

        // Sympathetic resonance: inactive open strings resonate when
        // excited by active strings through the bridge
        if self.sympathetic_mix > 0.001 {
            // Sync active mask from string states
            for i in 0..MAX_VOICES {
                self.string_coupler.set_active(i, self.strings[i].active);
            }
            let sympathetic = self.string_coupler.process_one(string_mix);
            string_mix += sympathetic;
        }

        let dry = string_mix * self.output_gain;

        // Apply body resonance via ModalBank — purely additive.
        // Two inputs to the body:
        //  1. Broadband noise burst (body_excitation): simulates the pluck transient
        //     transmitted through bridge → excites body modes regardless of note pitch
        //  2. Dry string signal (small coupling): ongoing string→body coupling
        // This combination gives the characteristic "wooden knock" attack + warm sustain.
        if self.body_mix > 0.001 {
            // Broadband burst: excites ALL body modes at pluck time.
            // LPF-filtered to keep energy below 4×f0 (set per note in note_on),
            // preventing high-freq click from body modes misaligned with low fundamentals.
            let burst = if self.body_excitation > BODY_EXCITATION_THRESHOLD {
                let noise = self.body_excite_lpf.process(self.body_noise.white())
                    * self.body_excitation;
                self.body_excitation *= BODY_EXCITATION_DECAY;
                noise
            } else {
                self.body_excitation = 0.0;
                0.0
            };
            // Small ongoing string coupling + burst → body resonator
            let body_input = dry * STRING_BODY_COUPLING + burst;
            let body_out = self.body.process_one(body_input);
            dry + body_out * self.body_mix
        } else {
            dry
        }
    }

    fn name(&self) -> &str {
        "Acoustic Guitar"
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
            _ => return Err(format!("Unknown acoustic_guitar param: '{}'", id)),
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
