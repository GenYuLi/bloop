//! Coupled unison strings via bridge scattering matrix.
//!
//! Piano notes in the tenor–treble range have 2–3 unison strings
//! tuned to nearly (but not exactly) the same pitch. These strings
//! are coupled through the shared bridge, creating:
//!
//! 1. **Prompt sound**: Initially in-phase strings drive the bridge
//!    strongly → fast energy transfer to soundboard → rapid decay
//! 2. **Aftersound**: Strings drift out of phase, bridge forces cancel
//!    → energy locked in strings → slow decay
//!
//! This dual-decay envelope is a signature characteristic of piano sound.
//!
//! Implementation: scattering matrix at the bridge junction.
//!   S = I - 2/(ΣZ_i + Z_bridge) × Z × [1 1 ... 1]
//!
//! References:
//! - Weinreich 1977: "Coupled piano strings"
//! - Bank 2000: "Physics-based sound synthesis of the piano"

use phys_core::biquad::Biquad;

use crate::hammer::{Hammer, HammerParams};
use crate::string_model::{StiffString, StringParams};

/// Maximum number of unison strings per key.
const MAX_UNISON: usize = 3;

/// Default unison detune spread in cents.
/// Real pianos have ~0.5–2 cents detuning between unison strings.
/// Calibration target (design 2026-07-06-cmaes-calibration §4.1 dim 8).
pub const DEFAULT_UNISON_DETUNE_CENTS: f64 = 1.0;

/// Default bridge impedance ratio Z_bridge / Z_string.
///
/// Sets the per-round-trip loss of the strings' IN-PHASE mode through the
/// bridge junction (anti-phase modes reflect losslessly — the Weinreich
/// aftersound). Common-mode reflection per trip is ρ = 1 − 2N/(N + Zb),
/// so decay rate ≈ −20·log₁₀(ρ)·f0 dB/s. At C4 (N=3, f0=262 Hz):
/// Zb=2000 → ρ≈0.997 → ~7 dB/s prompt decay, the literature magnitude
/// (Weinreich 1977). Calibration refines per note (design §4.1 dim 9).
pub const DEFAULT_BRIDGE_IMPEDANCE_RATIO: f64 = 2000.0;

/// Parameters for a coupled string group (one piano key).
#[derive(Debug, Clone)]
pub struct CoupledParams {
    /// Base string parameters (before detuning).
    pub string_params: StringParams,
    /// Hammer parameters.
    pub hammer_params: HammerParams,
    /// Number of unison strings (1, 2, or 3).
    pub num_unison: usize,
    /// Whether this key has a damper.
    pub has_damper: bool,
    /// Unison detune spread in cents (outermost string pair). Controls the
    /// beat rate and thus the prompt/aftersound knee position.
    pub detune_cents: f64,
    /// Bridge impedance ratio Z_bridge / Z_string. Controls how fast the
    /// in-phase mode drains through the bridge (prompt decay rate).
    pub bridge_ratio: f64,
    /// Injection pre-emphasis gain in dB (see `PREEMPH_GAIN_DB` docs):
    /// compensates the Hertzian force pulse's bandwidth limit. The pure
    /// contact-time rolloff leaves partial 5 at C4 ~47 dB below the
    /// fundamental — far duller than any real piano — so this gain is a
    /// primary calibration dimension for attack brightness.
    pub preemph_gain_db: f64,
}

/// Injection pre-emphasis gain in dB.
///
/// Hertzian hammer contact time τ ≈ 4ms limits the force pulse bandwidth to
/// ~1/τ ≈ 250 Hz. Without correction, only the fundamental is efficiently
/// excited; all upper harmonics are severely under-driven. This high-shelf
/// filter, applied to the hammer force BEFORE string injection, compensates
/// by boosting harmonic content in the attack transient only (the filter only
/// has an effect while the hammer is in contact; once the hammer leaves the
/// string the force drops to zero and no pre-emphasis passes through).
///
/// Unlike an output EQ, injection pre-emphasis is physically motivated:
/// it models the real piano hammer felt's non-uniform stiffness frequency
/// response, which naturally provides more HF content than the Hertzian
/// model predicts. Default only — `CoupledParams::preemph_gain_db` is a
/// calibration dimension.
pub const DEFAULT_PREEMPH_GAIN_DB: f64 = 10.0;

/// One piano key: hammer + coupled unison strings.
#[derive(Debug, Clone)]
pub struct CoupledStrings {
    /// The hammer.
    hammer: Hammer,
    /// Unison strings (1–3).
    strings: Vec<StiffString>,
    /// Number of active unison strings.
    num_strings: usize,
    /// Bridge impedance ratio (Z_bridge / Z_string).
    bridge_ratio: f64,
    /// Whether the key has a damper.
    has_damper: bool,
    /// Damper active (note off → damper closes).
    damper_on: bool,
    /// Damper decay rate (samples⁻¹).
    damper_decay: f64,
    /// Current output level (for damper envelope).
    damper_envelope: f64,
    /// Injection pre-emphasis: high-shelf applied to hammer force before
    /// string injection. Compensates for hammer contact-time bandwidth limit.
    /// Shelf frequency = 2×fundamental_hz (fundamental untouched, harmonics boosted).
    preemph: Biquad,
    /// Sample rate (retained for future Phase C soundboard integration).
    #[allow(dead_code)]
    sample_rate: f64,
}

impl CoupledStrings {
    /// Create a new coupled string group.
    pub fn new(params: &CoupledParams, sample_rate: f64) -> Self {
        let n = params.num_unison.clamp(1, MAX_UNISON);
        let strike_ratio = params.hammer_params.strike_ratio;

        // Create unison strings with slight detuning
        let mut strings = Vec::with_capacity(n);
        for i in 0..n {
            let detune = if n == 1 {
                0.0
            } else {
                // Spread detuning symmetrically around center
                let offset = (i as f64 - (n as f64 - 1.0) / 2.0) / (n as f64 - 1.0).max(1.0);
                offset * params.detune_cents
            };

            let freq_ratio = 2.0_f64.powf(detune / 1200.0);
            let mut sp = params.string_params;
            sp.fundamental_hz *= freq_ratio;

            strings.push(StiffString::new(sp, sample_rate, strike_ratio));
        }

        let hammer = Hammer::new(params.hammer_params, sample_rate);

        // Damper decay: ~50ms to silence
        let damper_decay = 1.0 - 1.0 / (0.05 * sample_rate);

        // Injection pre-emphasis: high-shelf at 2×fundamental_hz, +14dB.
        // Audio EQ Cookbook high-shelf formula (S=1, maximally-flat transition).
        // Shelf at 2×f0 leaves the fundamental unchanged and boosts 2nd harmonic
        // by ~+7dB (shelf midpoint), 3rd harmonic onward by the full +14dB.
        let preemph = {
            let shelf_freq = (2.0 * params.string_params.fundamental_hz).min(sample_rate * 0.45);
            let a = 10.0_f64.powf(params.preemph_gain_db / 40.0);
            let a_sqrt = a.sqrt();
            let w0 = 2.0 * std::f64::consts::PI * shelf_freq / sample_rate;
            let cos_w0 = w0.cos();
            let sin_w0 = w0.sin();
            // S=1 → alpha_s = sin(w0)/2 * sqrt(2)
            let alpha_s = sin_w0 / 2.0 * 2.0_f64.sqrt();
            let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + 2.0 * a_sqrt * alpha_s);
            let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
            let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - 2.0 * a_sqrt * alpha_s);
            let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + 2.0 * a_sqrt * alpha_s;
            let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
            let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - 2.0 * a_sqrt * alpha_s;
            Biquad::from_coefficients(b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0)
        };

        Self {
            hammer,
            strings,
            num_strings: n,
            bridge_ratio: params.bridge_ratio,
            has_damper: params.has_damper,
            damper_on: true,
            damper_decay,
            damper_envelope: 1.0,
            preemph,
            sample_rate,
        }
    }

    /// Trigger the key (note on).
    pub fn note_on(&mut self, midi_velocity: u8) {
        self.hammer.strike(midi_velocity);
        self.preemph.reset(); // Clear IIR state for a clean attack transient
        self.damper_on = false; // Lift damper
        self.damper_envelope = 1.0;
    }

    /// Release the key (note off).
    pub fn note_off(&mut self) {
        if self.has_damper {
            self.damper_on = true;
        }
    }

    /// Process one sample.
    ///
    /// Returns the bridge output (sum of all string forces at bridge).
    #[inline]
    pub fn process_one(&mut self) -> f64 {
        // 1. Read string displacement at strike point (average of all strings)
        let y_avg = if self.hammer.is_active() {
            self.strings
                .iter()
                .map(|s| s.displacement_at_strike())
                .sum::<f64>()
                / self.num_strings as f64
        } else {
            0.0
        };

        // 2. Hammer ODE step + injection pre-emphasis
        // Pre-emphasis is applied to the hammer force, boosting upper harmonics
        // during the attack transient (only while hammer is in contact, ~4ms).
        // Always processed — even when force is zero — so filter state decays
        // naturally between notes, preventing accumulation across repeated strikes.
        let force_raw = self.hammer.process_one(y_avg);
        let force = self.preemph.process(force_raw);

        // 3. Bridge junction with scattering (Weinreich 1977).
        //
        // All unison strings terminate on ONE bridge point of impedance
        // Z_bridge. With string impedances normalized to 1, junction
        // velocity is v = 2·Σa_i / (N + Zb) and the wave scattered back
        // into string i is b_i = v − a_i.
        //
        // Two limits show the physics:
        //   Zb → ∞:  v = 0, b_i = −a_i        (rigid bridge, no coupling)
        //   in-phase mode (all a equal):       reflects with ρ = 1−2N/(N+Zb)
        //                                      → energy drains → PROMPT decay
        //   anti-phase modes (Σa = 0): v = 0 → reflect losslessly
        //                                      → energy locked → AFTERSOUND
        // Detuned strings drift from in-phase to anti-phase, so the output
        // migrates from fast to slow decay — the dual-decay envelope.
        let mut waves = [0.0f64; MAX_UNISON];
        for (i, string) in self.strings.iter_mut().enumerate() {
            waves[i] = string.bridge_wave();
        }
        let wave_sum: f64 = waves[..self.num_strings].iter().sum();
        let junction_v = 2.0 * wave_sum / (self.num_strings as f64 + self.bridge_ratio);

        let string_force = force / self.num_strings as f64;
        for (i, string) in self.strings.iter_mut().enumerate() {
            string.finish_sample(junction_v - waves[i], string_force);
        }

        // 4. Bridge output drives the soundboard: proportional to junction
        // velocity; scaled by (N+Zb)/(2N) = mean(a_i) to keep the output
        // level independent of the coupling strength.
        let mut output = wave_sum / self.num_strings as f64;

        // 6. Apply damper envelope
        if self.damper_on && self.has_damper {
            self.damper_envelope *= self.damper_decay;
            output *= self.damper_envelope;
        }

        output
    }

    /// Whether any string is still producing significant output.
    pub fn is_active(&self) -> bool {
        if self.damper_on && self.damper_envelope < 1e-6 {
            return false;
        }
        true // Strings always ring until damped
    }

    /// Reset all state.
    pub fn clear(&mut self) {
        self.hammer.reset();
        for string in &mut self.strings {
            string.clear();
        }
        self.preemph.reset();
        self.damper_on = true;
        self.damper_envelope = 1.0;
    }

    /// Get the number of unison strings.
    pub fn num_strings(&self) -> usize {
        self.num_strings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_c4_params() -> CoupledParams {
        CoupledParams {
            string_params: StringParams::new(261.63, 0.0012, 1.0, 1.3e-8),
            hammer_params: HammerParams::new(0.007, 4e8, 3.0, 0.125),
            num_unison: 3,
            has_damper: true,
            detune_cents: DEFAULT_UNISON_DETUNE_CENTS,
            bridge_ratio: DEFAULT_BRIDGE_IMPEDANCE_RATIO,
            preemph_gain_db: DEFAULT_PREEMPH_GAIN_DB,
        }
    }

    #[test]
    fn test_coupled_strings_creation() {
        let params = make_c4_params();
        let cs = CoupledStrings::new(&params, 44100.0);
        assert_eq!(cs.num_strings(), 3);
    }

    #[test]
    fn test_note_on_produces_output() {
        let params = make_c4_params();
        let mut cs = CoupledStrings::new(&params, 44100.0);
        cs.note_on(80);

        let mut max_out = 0.0_f64;
        for _ in 0..4410 {
            let out = cs.process_one();
            max_out = max_out.max(out.abs());
        }

        assert!(max_out > 1e-8, "should produce output, got max={max_out}");
    }

    #[test]
    fn test_damper_silences() {
        let params = make_c4_params();
        let mut cs = CoupledStrings::new(&params, 44100.0);
        cs.note_on(80);

        // Play for 100ms
        for _ in 0..4410 {
            cs.process_one();
        }

        // Release
        cs.note_off();

        // After damper settles (~200ms), should be much quieter
        let mut max_before_damp = 0.0_f64;
        let mut max_after_damp = 0.0_f64;
        for i in 0..22050 {
            let out = cs.process_one();
            if i < 1000 {
                max_before_damp = max_before_damp.max(out.abs());
            }
            if i > 20000 {
                max_after_damp = max_after_damp.max(out.abs());
            }
        }

        assert!(
            max_after_damp < max_before_damp * 0.1,
            "damper should reduce output: before={max_before_damp:.8}, after={max_after_damp:.8}"
        );
    }

    #[test]
    fn test_single_string_bass() {
        // Bass notes have single strings
        let params = CoupledParams {
            string_params: StringParams::new(27.5, 0.00012, 0.5, 6.25e-9),
            hammer_params: HammerParams::new(0.011, 1e8, 2.5, 0.125),
            num_unison: 1,
            has_damper: true,
            detune_cents: DEFAULT_UNISON_DETUNE_CENTS,
            bridge_ratio: DEFAULT_BRIDGE_IMPEDANCE_RATIO,
            preemph_gain_db: DEFAULT_PREEMPH_GAIN_DB,
        };
        let mut cs = CoupledStrings::new(&params, 44100.0);
        cs.note_on(80);

        let mut max_out = 0.0_f64;
        for _ in 0..44100 {
            let out = cs.process_one();
            max_out = max_out.max(out.abs());
        }
        assert!(max_out > 0.0, "bass string should produce output");
    }

    #[test]
    fn test_clear_silences() {
        let params = make_c4_params();
        let mut cs = CoupledStrings::new(&params, 44100.0);
        cs.note_on(80);
        for _ in 0..1000 {
            cs.process_one();
        }
        cs.clear();
        let out = cs.process_one();
        assert!(out.abs() < 1e-10, "should be silent after clear");
    }

    /// Render `secs` of output for a C4 key with the given unison detune.
    fn render_c4(detune_cents: f64, secs: f64) -> Vec<f64> {
        let mut params = make_c4_params();
        params.detune_cents = detune_cents;
        params.has_damper = false; // let it ring for decay analysis
        let mut cs = CoupledStrings::new(&params, 44100.0);
        cs.note_on(80);
        (0..(secs * 44100.0) as usize)
            .map(|_| cs.process_one())
            .collect()
    }

    /// Fit the fundamental's decay envelope with phys-measure, peak-held
    /// to bridge unison-beat nulls (same preprocessing as analyze_note).
    fn fundamental_decay(buf: &[f64]) -> phys_measure::decay_fit::DecayFit {
        let env = phys_measure::partials::partial_envelope(buf, 44100.0, 261.63, 30.0);
        let region: Vec<(f64, f64)> = env
            .iter()
            .copied()
            .filter(|&(t, _)| (0.05..5.8).contains(&t))
            .collect();
        let held = phys_measure::partials::peak_hold(&region, 0.7);
        phys_measure::decay_fit::fit_decay(&held).unwrap()
    }

    /// The Weinreich mechanism (master plan §2.3 / C0.2): bridge coupling
    /// with detuned unisons must produce a real dual decay — in-phase
    /// energy drains through the bridge (prompt), anti-phase energy
    /// survives (aftersound). With zero detune the strings stay locked in
    /// the in-phase mode forever, so the decay must be single-segment.
    ///
    /// (Knee-position-vs-detune monotonicity is deliberately NOT asserted:
    /// on beat-modulated envelopes the knee estimator is not a stable
    /// ordering statistic; that relationship is exercised through the full
    /// calibration loss in Phase C1 instead.)
    #[test]
    fn bridge_coupling_produces_dual_decay_only_with_detune() {
        use phys_measure::decay_fit::DecayFit;

        // 2 cents: the realistic unison spread. Beyond ~3 cents the energy
        // recycles between string configurations fast enough that the
        // envelope becomes a damped oscillation rather than two clean
        // slopes — real pianos are tuned inside the two-slope regime.
        let fit = fundamental_decay(&render_c4(2.0, 6.0));
        let DecayFit::Dual(d) = fit else {
            panic!("detune 2c: expected dual decay, got {fit:?}");
        };
        assert!(
            d.after.t60() > d.prompt.t60(),
            "aftersound must be slower: prompt {} vs after {}",
            d.prompt.t60(),
            d.after.t60()
        );

        let fit = fundamental_decay(&render_c4(0.0, 6.0));
        assert!(
            matches!(fit, DecayFit::Single(_)),
            "zero detune must stay in-phase (single decay), got {fit:?}"
        );
    }
}
