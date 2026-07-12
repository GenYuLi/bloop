//! 9-dimensional normalized parameter space (calibration design §4).
//!
//! CMA-ES works in [0,1]^9; physical values are decoded per-spec with
//! linear or log mapping. Log scale is essential for parameters spanning
//! decades (stiffness 1e8–1e11): linear search there would spend all its
//! effort inside the top decade.
//!
//! `f0` is deliberately NOT a dimension: it is taken from the reference
//! measurement (stretch tuning included), avoiding entanglement with B.

use phys_piano::coupled_strings::CoupledParams;
use phys_piano::piano::params_for_note;

/// Number of calibrated dimensions. The design doc's 11-dim vector
/// included Stulov α/β, which the hammer model does not yet have
/// (master plan §2.2) — those join in Phase P1 if attack diagnosis
/// demands them. Dim 9 (preemph gain) was added when C1 diagnosis showed
/// the Hertzian force pulse leaves partial 5 at −47 dB: attack brightness
/// needs its own identifiable knob.
pub const NUM_PARAMS: usize = 10;

/// Scale of the soft out-of-bounds penalty added by `clamp_penalty`.
const CLAMP_PENALTY_SCALE: f64 = 100.0;

/// One dimension of the search space.
#[derive(Debug, Clone, Copy)]
pub struct ParamSpec {
    pub name: &'static str,
    pub lo: f64,
    pub hi: f64,
    pub log_scale: bool,
}

/// The calibrated dimensions, in vector order (calibration design §4.1).
pub const PARAM_SPECS: [ParamSpec; NUM_PARAMS] = [
    ParamSpec {
        name: "hammer_stiffness",
        lo: 1e8,
        // Stulov-form generalized stiffness reaches ~1e12 for hard treble
        // hammers; A1's C2 fit also pinned the old 1e11 cap.
        hi: 1e12,
        log_scale: true,
    },
    ParamSpec {
        name: "hammer_exponent",
        lo: 2.0,
        hi: 4.0,
        log_scale: false,
    },
    ParamSpec {
        name: "strike_ratio",
        lo: 0.06,
        hi: 0.16,
        log_scale: false,
    },
    ParamSpec {
        name: "b_coefficient",
        lo: 1e-5,
        hi: 0.2,
        log_scale: true,
    },
    ParamSpec {
        name: "b1_damping",
        lo: 0.01,
        hi: 5.0,
        log_scale: true,
    },
    ParamSpec {
        name: "b2_damping",
        lo: 1e-11,
        hi: 1e-6,
        log_scale: true,
    },
    ParamSpec {
        name: "detune_cents",
        lo: 0.0,
        // Measured unison spread in real pianos reaches ~8 cents in the
        // treble (Kirk 1959 tolerance study); C7's C2 fit pinned the old 3.
        hi: 8.0,
        log_scale: false,
    },
    ParamSpec {
        name: "bridge_ratio",
        // Killer-octave treble = low impedance ratio (fast energy drain);
        // C7's C2 fit sat at 217 against the old lo of 200.
        lo: 5e1,
        hi: 2e4,
        log_scale: true,
    },
    ParamSpec {
        name: "output_gain",
        lo: 0.1,
        hi: 10.0,
        log_scale: true,
    },
    ParamSpec {
        name: "preemph_gain_db",
        lo: 0.0,
        // Diagnostic headroom: C7's C2 fit pinned the old 40. A fit that
        // wants > 40 dB of pre-emphasis is a loud structural signal (hammer
        // force spectrum too steep in the treble) — let it show, feed P1.
        hi: 60.0,
        log_scale: false,
    },
];

/// Map a normalized vector (clamped to [0,1]) to physical values.
pub fn decode(x_norm: &[f64]) -> [f64; NUM_PARAMS] {
    let mut out = [0.0; NUM_PARAMS];
    for (o, (x, spec)) in out.iter_mut().zip(x_norm.iter().zip(&PARAM_SPECS)) {
        let x = x.clamp(0.0, 1.0);
        *o = if spec.log_scale {
            spec.lo * (spec.hi / spec.lo).powf(x)
        } else {
            spec.lo + x * (spec.hi - spec.lo)
        };
    }
    out
}

/// Inverse of `decode` for in-range physical values.
pub fn encode(phys: &[f64; NUM_PARAMS]) -> [f64; NUM_PARAMS] {
    let mut out = [0.0; NUM_PARAMS];
    for (o, (p, spec)) in out.iter_mut().zip(phys.iter().zip(&PARAM_SPECS)) {
        *o = if spec.log_scale {
            (p / spec.lo).ln() / (spec.hi / spec.lo).ln()
        } else {
            (p - spec.lo) / (spec.hi - spec.lo)
        };
    }
    out
}

/// Soft barrier for out-of-bounds proposals: zero inside [0,1]^n, growing
/// quadratically outside. Added to the loss so CMA-ES learns the bounds
/// instead of bouncing off hard clamps with no gradient information.
pub fn clamp_penalty(x_norm: &[f64]) -> f64 {
    x_norm
        .iter()
        .map(|&x| {
            let overshoot = (x - 1.0).max(0.0) + (-x).max(0.0);
            overshoot * overshoot * CLAMP_PENALTY_SCALE
        })
        .sum()
}

/// Build renderable note parameters from a decoded physical vector.
///
/// Non-calibrated structure (hammer mass, unison count, damper presence)
/// comes from the `params_for_note` tables; `f0_ref` is the fundamental
/// measured from the reference recording. Returns the params plus the
/// output gain to apply to the rendered buffer.
pub fn to_note_params(phys: &[f64; NUM_PARAMS], midi: u8, f0_ref: f64) -> (CoupledParams, f64) {
    let mut params = params_for_note(midi);
    params.hammer_params.stiffness = phys[0];
    params.hammer_params.exponent = phys[1];
    params.hammer_params.strike_ratio = phys[2];
    params.string_params.fundamental_hz = f0_ref;
    params.string_params.b_coefficient = phys[3];
    params.string_params.b1_damping = phys[4];
    params.string_params.b2_damping = phys[5];
    params.detune_cents = phys[6];
    params.bridge_ratio = phys[7];
    params.preemph_gain_db = phys[9];
    (params, phys[8])
}

#[cfg(test)]
mod tests {
    use super::*;

    use approx::assert_relative_eq;

    #[test]
    fn decode_endpoints_hit_spec_bounds() {
        let lo = decode(&[0.0; NUM_PARAMS]);
        let hi = decode(&[1.0; NUM_PARAMS]);
        for i in 0..NUM_PARAMS {
            assert_relative_eq!(lo[i], PARAM_SPECS[i].lo, max_relative = 1e-12);
            assert_relative_eq!(hi[i], PARAM_SPECS[i].hi, max_relative = 1e-12);
        }
    }

    #[test]
    fn encode_decode_roundtrip() {
        let x = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.35];
        let back = encode(&decode(&x));
        for (a, b) in x.iter().zip(&back) {
            assert_relative_eq!(a, b, epsilon = 1e-12);
        }
    }

    #[test]
    fn out_of_range_is_clamped_and_penalized() {
        let x = [1.5, -0.2, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5];
        let phys = decode(&x);
        assert_relative_eq!(phys[0], PARAM_SPECS[0].hi, max_relative = 1e-12);
        assert_relative_eq!(phys[1], PARAM_SPECS[1].lo, max_relative = 1e-12);
        assert!(clamp_penalty(&x) > 0.0);
        assert_eq!(clamp_penalty(&[0.5; NUM_PARAMS]), 0.0);
    }

    #[test]
    fn c2_pinned_values_sit_strictly_interior() {
        // C2 lesson (2026-07-13): the anchor calibrations pinned four
        // parameters against the box — C7 wanted detune=3.0 (old hi),
        // preemph=40 (old hi), bridge_ratio=217 (old lo 200); A1 wanted
        // stiffness=8.3e10 (97% of the old log range). A bound-pinned
        // optimum is unreadable: it means "more than allowed", not a
        // value. The box must contain those points as interior so the
        // C3 sweep can express what the data asks for.
        let mut phys = decode(&[0.5; NUM_PARAMS]);
        phys[0] = 8.3e10; // A1 hammer_stiffness
        phys[6] = 3.0; // C7 detune_cents
        phys[7] = 217.0; // C7 bridge_ratio
        phys[9] = 40.0; // C7 preemph_gain_db
        let x = encode(&phys);
        for &i in &[0usize, 6, 7, 9] {
            assert!(
                x[i] > 0.02 && x[i] < 0.98,
                "{} encodes to {:.3} — still pinned at a bound",
                PARAM_SPECS[i].name,
                x[i]
            );
        }
    }

    #[test]
    fn note_params_carry_overrides_and_reference_f0() {
        let phys = decode(&[0.5; NUM_PARAMS]);
        let (params, gain) = to_note_params(&phys, 60, 261.47);
        assert_eq!(params.string_params.fundamental_hz, 261.47);
        assert_eq!(params.string_params.b_coefficient, phys[3]);
        assert_eq!(params.detune_cents, phys[6]);
        assert_eq!(params.bridge_ratio, phys[7]);
        assert_eq!(gain, phys[8]);
        // Structure not in the vector stays table-driven.
        assert_eq!(params.num_unison, 3);
        assert!(params.has_damper);
    }
}
