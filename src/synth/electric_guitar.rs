use crate::dsp::effects::{Delay, Distortion, EffectChain, Reverb, ToneStack};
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
/// Key differences from acoustic:
/// - Solid body (body_mix = 0) — no acoustic body resonance
/// - Physics-based pickup: velocity sensing tilt + RLC resonance
/// - Cabinet simulation: LP roll-off above 5 kHz (speakers don't go higher)
/// - Default effects: distortion → delay → reverb
pub struct ElectricGuitar {
    guitar: AcousticGuitar,
    pickup: PickupModel,
    cabinet: BiquadFilter,
    effect_chain: EffectChain,
    sample_rate: f32,
}

impl ElectricGuitar {
    pub fn new(sample_rate: f32) -> Self {
        Self::with_pickup(PickupType::SingleCoil, sample_rate)
    }

    pub fn with_pickup(pickup_type: PickupType, sample_rate: f32) -> Self {
        let mut guitar = AcousticGuitar::new(sample_rate);
        // Solid body: bypass acoustic body resonance entirely
        guitar.body_mix = 0.0;

        let pickup = PickupModel::new(pickup_type, sample_rate);

        // Cabinet simulation: LP at 5 kHz removes fizzy highs
        let cabinet = BiquadFilter::new(FilterType::LowPass, 5000.0, 0.707, sample_rate);

        // Electric guitar effects: distortion → tone stack → delay → reverb
        let mut effect_chain = EffectChain::new();
        effect_chain.distortion = Some(Distortion::new(6.0, 0.7, 0.9));
        effect_chain.tone_stack = Some(ToneStack::fender(sample_rate));
        effect_chain.delay = Some(Delay::new(0.35, 0.25, 0.15, sample_rate));
        effect_chain.reverb = Some(Reverb::new(1.2, 0.15, sample_rate));

        Self {
            guitar,
            pickup,
            cabinet,
            effect_chain,
            sample_rate,
        }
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

        // Pickup coloring — resonant mid-boost
        let pickup_out = self.pickup.process(raw);

        // Cabinet — roll off fizzy highs
        let cab_out = self.cabinet.process(pickup_out);

        // Effect chain: distortion → delay → reverb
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
        self.cabinet.set_params(5000.0, 0.707, rate);
    }

    fn params(&self) -> Vec<ParamDescriptor> {
        let mut params = self.guitar.params();
        // Add electric-specific params
        if let Some(ref dist) = self.effect_chain.distortion {
            params.push(ParamDescriptor {
                id: "dist_drive", name: "Distortion Drive",
                min: 1.0, max: 30.0, default: 6.0, value: dist.drive,
                unit: "", step: 0.5,
            });
        }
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
            "dist_drive" => {
                if let Some(ref mut dist) = self.effect_chain.distortion {
                    dist.drive = value.clamp(1.0, 30.0);
                }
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
            "dist_drive" => self.effect_chain.distortion.as_ref().map(|d| d.drive),
            "delay_time" => self.effect_chain.delay.as_ref().map(|d| d.time),
            "delay_feedback" => self.effect_chain.delay.as_ref().map(|d| d.feedback),
            "reverb_decay" => self.effect_chain.reverb.as_ref().map(|r| r.decay),
            "reverb_mix" => self.effect_chain.reverb.as_ref().map(|r| r.mix),
            _ => self.guitar.get_param(id),
        }
    }
}
