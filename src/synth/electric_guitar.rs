use crate::dsp::effects::{
    AmpPreset, CabinetModel, Delay, EffectChain, MultiStageDistortion, Reverb, ToneStack,
};
use crate::dsp::filter::{BiquadFilter, FilterType};
use crate::synth::acoustic_guitar::AcousticGuitar;
use crate::synth::instrument::{Instrument, ParamDescriptor};

// ---------------------------------------------------------------------------
// Pickup RLC model — physics-based magnetic pickup simulation
// ---------------------------------------------------------------------------

/// Pickup type presets with physically-measured RLC values.
/// Ref: Horton & Moore 2009, Zollner "Physics of the Electric Guitar".
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PickupType {
    SingleCoil,
    Humbucker,
    P90,
}

/// Resonant frequency from RLC: f = 1 / (2π√(LC)).
fn rlc_resonance(inductance: f32, capacitance: f32) -> f32 {
    1.0 / (2.0 * std::f32::consts::PI * (inductance * capacitance).sqrt())
}

/// Q factor for RLC: Q = (1/R) * √(L/C).
fn rlc_q(inductance: f32, capacitance: f32, resistance: f32) -> f32 {
    (1.0 / resistance) * (inductance / capacitance).sqrt()
}

/// Physics-based magnetic pickup model.
///
/// Two components:
/// 1. Velocity sensing tilt: pickups sense string velocity (dΦ/dt),
///    not displacement. This gives a +6dB/oct rising slope (highpass).
/// 2. RLC resonance peak: coil inductance + cable capacitance form
///    a resonant circuit with a peak at f_res = 1/(2π√(LC)).
///    Single-coil ~4.5kHz (bright), humbucker ~3.2kHz (warm).
struct PickupModel {
    /// +6dB/oct velocity sensing tilt (1st-order highpass)
    velocity_hp: BiquadFilter,
    /// RLC resonance peak
    resonance: BiquadFilter,
    pickup_type: PickupType,
}

impl PickupModel {
    fn new(pickup_type: PickupType, sample_rate: f32) -> Self {
        let (inductance, resistance, capacitance) = match pickup_type {
            PickupType::SingleCoil => (2.5, 6000.0, 500e-12_f32),
            PickupType::Humbucker  => (5.0, 10000.0, 500e-12_f32),
            PickupType::P90        => (3.5, 7500.0, 500e-12_f32),
        };

        let f_res = rlc_resonance(inductance, capacitance);
        let q = rlc_q(inductance, capacitance, resistance);

        // Velocity sensing: 1st-order HP at low frequency for +6dB/oct tilt.
        // Cutoff at 80Hz so it doesn't cut bass fundamentals too much.
        let velocity_hp = BiquadFilter::new(FilterType::HighPass, 80.0, 0.707, sample_rate);

        // RLC resonance: peaking EQ at the resonant frequency.
        // Gain scaled by Q (higher Q = sharper, louder peak).
        let gain_db = (q * 2.5).min(14.0);
        let resonance = BiquadFilter::new_peaking(f_res, q, gain_db, sample_rate);

        Self { velocity_hp, resonance, pickup_type }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let tilted = self.velocity_hp.process(input);
        self.resonance.process(tilted)
    }

    fn set_sample_rate(&mut self, rate: f32) {
        // Recalculate for new sample rate
        *self = Self::new(self.pickup_type, rate);
    }
}

// ---------------------------------------------------------------------------
// ElectricGuitar
// ---------------------------------------------------------------------------

/// Electric guitar built on the AcousticGuitar physical model.
///
/// Signal chain: String → Pickup → Preamp (multi-stage) → ToneStack → Cabinet → Effects
///
/// Key differences from acoustic:
/// - Solid body (body_mix = 0) — no acoustic body resonance
/// - Physics-based pickup: velocity sensing tilt + RLC resonance
/// - Multi-stage tube preamp distortion (1-3 cascaded stages)
/// - Parametric cabinet model (4 biquads approximate real speaker response)
/// - Default effects: delay → reverb
pub struct ElectricGuitar {
    guitar: AcousticGuitar,
    pickup: PickupModel,
    preamp: MultiStageDistortion,
    tone_stack: ToneStack,
    cabinet: CabinetModel,
    effect_chain: EffectChain,
    amp_preset: AmpPreset,
    sample_rate: f32,
}

impl ElectricGuitar {
    pub fn new(sample_rate: f32) -> Self {
        Self::with_amp(PickupType::SingleCoil, AmpPreset::Crunch, sample_rate)
    }

    /// Create with specific pickup and amp preset.
    pub fn with_amp(pickup_type: PickupType, preset: AmpPreset, sample_rate: f32) -> Self {
        let mut guitar = AcousticGuitar::new(sample_rate);
        guitar.body_mix = 0.0;

        let pickup = PickupModel::new(pickup_type, sample_rate);
        let (preamp, tone_stack, cabinet) = preset.build(sample_rate);

        let mut effect_chain = EffectChain::new();
        effect_chain.delay = Some(Delay::new(0.35, 0.25, 0.15, sample_rate));
        effect_chain.reverb = Some(Reverb::new(1.2, 0.15, sample_rate));

        Self {
            guitar,
            pickup,
            preamp,
            tone_stack,
            cabinet,
            effect_chain,
            amp_preset: preset,
            sample_rate,
        }
    }

    /// Clean preset: single-coil + 1-stage + Fender cab
    pub fn clean(sample_rate: f32) -> Self {
        Self::with_amp(PickupType::SingleCoil, AmpPreset::Clean, sample_rate)
    }

    /// Crunch preset: humbucker + 2-stage + Marshall cab
    pub fn crunch(sample_rate: f32) -> Self {
        Self::with_amp(PickupType::Humbucker, AmpPreset::Crunch, sample_rate)
    }

    /// Overdrive preset: humbucker + 2-stage high gain + Marshall cab
    pub fn overdrive(sample_rate: f32) -> Self {
        Self::with_amp(PickupType::Humbucker, AmpPreset::Overdrive, sample_rate)
    }

    /// High-gain preset: humbucker + 3-stage + Marshall cab
    pub fn high_gain(sample_rate: f32) -> Self {
        Self::with_amp(PickupType::Humbucker, AmpPreset::HighGain, sample_rate)
    }
}

impl Instrument for ElectricGuitar {
    fn note_on(&mut self, note: u8, velocity: f32) {
        self.guitar.note_on(note, velocity);
    }

    fn note_off(&mut self, note: u8) {
        self.guitar.note_off(note);
    }

    fn process(&mut self) -> f32 {
        // Dry string output (no acoustic body)
        let raw = self.guitar.process();

        // Pickup coloring — velocity sensing tilt + RLC resonance
        let pickup_out = self.pickup.process(raw);

        // Preamp — multi-stage tube distortion
        let preamp_out = self.preamp.process(pickup_out);

        // Tone stack — bass/mid/treble EQ
        let eq_out = self.tone_stack.process(preamp_out);

        // Cabinet — parametric speaker simulation
        let cab_out = self.cabinet.process(eq_out);

        // Post-effects: delay → reverb
        let output = self.effect_chain.process(cab_out);

        output.clamp(-1.0, 1.0)
    }

    fn name(&self) -> &str {
        "Electric Guitar"
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.sample_rate = rate;
        self.guitar.set_sample_rate(rate);
        self.pickup.set_sample_rate(rate);
        // Rebuild preamp/tone_stack/cabinet for new sample rate
        let (preamp, tone_stack, cabinet) = self.amp_preset.build(rate);
        self.preamp = preamp;
        self.tone_stack = tone_stack;
        self.cabinet = cabinet;
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        let mut params = self.guitar.params();
        // Amp model params
        params.push(ParamDescriptor {
            id: "amp_preset", name: "Amp Preset",
            min: 0.0, max: 3.0, default: 1.0,
            value: match self.amp_preset {
                AmpPreset::Clean => 0.0,
                AmpPreset::Crunch => 1.0,
                AmpPreset::Overdrive => 2.0,
                AmpPreset::HighGain => 3.0,
            },
            unit: "", step: 1.0,
        });
        params.push(ParamDescriptor {
            id: "drive", name: "Drive",
            min: 1.0, max: 20.0, default: 5.0,
            value: self.preamp.stage_gains[0] / 0.6, // approximate total drive
            unit: "", step: 0.5,
        });
        params.push(ParamDescriptor {
            id: "bass", name: "Bass",
            min: 0.0, max: 1.0, default: 0.5, value: self.tone_stack.bass,
            unit: "", step: 0.01,
        });
        params.push(ParamDescriptor {
            id: "mid", name: "Mid",
            min: 0.0, max: 1.0, default: 0.5, value: self.tone_stack.mid,
            unit: "", step: 0.01,
        });
        params.push(ParamDescriptor {
            id: "treble", name: "Treble",
            min: 0.0, max: 1.0, default: 0.5, value: self.tone_stack.treble,
            unit: "", step: 0.01,
        });
        // Post-effects
        if let Some(ref delay) = self.effect_chain.delay {
            params.push(ParamDescriptor {
                id: "delay_time", name: "Delay Time",
                min: 0.05, max: 1.0, default: 0.35, value: delay.time,
                unit: "s", step: 0.01,
            });
            params.push(ParamDescriptor {
                id: "delay_feedback", name: "Delay Feedback",
                min: 0.0, max: 0.9, default: 0.25, value: delay.feedback,
                unit: "", step: 0.01,
            });
        }
        if let Some(ref reverb) = self.effect_chain.reverb {
            params.push(ParamDescriptor {
                id: "reverb_decay", name: "Reverb Decay",
                min: 0.1, max: 5.0, default: 1.2, value: reverb.decay,
                unit: "s", step: 0.1,
            });
            params.push(ParamDescriptor {
                id: "reverb_mix", name: "Reverb Mix",
                min: 0.0, max: 1.0, default: 0.15, value: reverb.mix,
                unit: "", step: 0.01,
            });
        }
        params
    }

    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String> {
        match id {
            "amp_preset" => {
                let preset = match value.round() as i32 {
                    0 => AmpPreset::Clean,
                    1 => AmpPreset::Crunch,
                    2 => AmpPreset::Overdrive,
                    _ => AmpPreset::HighGain,
                };
                let (preamp, tone_stack, cabinet) = preset.build(self.sample_rate);
                self.preamp = preamp;
                self.tone_stack = tone_stack;
                self.cabinet = cabinet;
                self.amp_preset = preset;
            }
            "drive" => {
                let drive = value.clamp(1.0, 20.0);
                // Redistribute gain across existing stages
                let n = self.preamp.num_stages;
                match n {
                    1 => self.preamp.stage_gains[0] = drive,
                    2 => {
                        self.preamp.stage_gains[0] = drive * 0.6;
                        self.preamp.stage_gains[1] = drive * 0.5;
                    }
                    _ => {
                        self.preamp.stage_gains[0] = drive * 0.5;
                        self.preamp.stage_gains[1] = drive * 0.4;
                        self.preamp.stage_gains[2] = drive * 0.35;
                    }
                }
            }
            "bass" => {
                self.tone_stack = ToneStack::new(
                    value.clamp(0.0, 1.0),
                    self.tone_stack.mid,
                    self.tone_stack.treble,
                    self.sample_rate,
                );
            }
            "mid" => {
                self.tone_stack = ToneStack::new(
                    self.tone_stack.bass,
                    value.clamp(0.0, 1.0),
                    self.tone_stack.treble,
                    self.sample_rate,
                );
            }
            "treble" => {
                self.tone_stack = ToneStack::new(
                    self.tone_stack.bass,
                    self.tone_stack.mid,
                    value.clamp(0.0, 1.0),
                    self.sample_rate,
                );
            }
            "delay_time" => {
                if let Some(ref mut delay) = self.effect_chain.delay {
                    delay.time = value.clamp(0.05, 1.0);
                }
            }
            "delay_feedback" => {
                if let Some(ref mut delay) = self.effect_chain.delay {
                    delay.feedback = value.clamp(0.0, 0.9);
                }
            }
            "reverb_decay" => {
                if let Some(ref mut reverb) = self.effect_chain.reverb {
                    reverb.decay = value.clamp(0.1, 5.0);
                }
            }
            "reverb_mix" => {
                if let Some(ref mut reverb) = self.effect_chain.reverb {
                    reverb.mix = value.clamp(0.0, 1.0);
                }
            }
            _ => return self.guitar.set_param(id, value),
        }
        Ok(())
    }

    fn get_param(&self, id: &str) -> Option<f32> {
        match id {
            "amp_preset" => Some(match self.amp_preset {
                AmpPreset::Clean => 0.0,
                AmpPreset::Crunch => 1.0,
                AmpPreset::Overdrive => 2.0,
                AmpPreset::HighGain => 3.0,
            }),
            "drive" => Some(self.preamp.stage_gains[0] / 0.6),
            "bass" => Some(self.tone_stack.bass),
            "mid" => Some(self.tone_stack.mid),
            "treble" => Some(self.tone_stack.treble),
            "delay_time" => self.effect_chain.delay.as_ref().map(|d| d.time),
            "delay_feedback" => self.effect_chain.delay.as_ref().map(|d| d.feedback),
            "reverb_decay" => self.effect_chain.reverb.as_ref().map(|r| r.decay),
            "reverb_mix" => self.effect_chain.reverb.as_ref().map(|r| r.mix),
            _ => self.guitar.get_param(id),
        }
    }
}
