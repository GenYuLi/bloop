//! Stiff piano string: DWGS (Digital Waveguide with Stiffness).
//!
//! Assembles phys-core primitives into a complete string model:
//! - DelayLine: traveling wave propagation
//! - AllpassChain: inharmonicity from string stiffness (B coefficient)
//! - Biquad loss filter: frequency-dependent damping
//!
//! The string is modeled as two delay lines (upper/lower rails) with
//! a single loss+dispersion filter at the bridge end. Force injection
//! from the hammer enters at the strike point.
//!
//! References:
//! - Smith 1992: "Physical modeling using digital waveguides"
//! - Bank & Sujbert 2005: frequency-dependent loss filter design
//! - Rauhala & Välimäki 2006: tunable dispersion filter

use phys_core::allpass::AllpassChain;
use phys_core::biquad::Biquad;
use phys_core::delay_line::DelayLine;

/// String parameters for one piano string.
#[derive(Debug, Clone, Copy)]
pub struct StringParams {
    /// Fundamental frequency in Hz.
    pub fundamental_hz: f64,
    /// Inharmonicity coefficient B = π²Ed⁴/(64TL²).
    pub b_coefficient: f64,
    /// Frequency-independent damping (air resistance), 1/s.
    pub b1_damping: f64,
    /// Frequency-dependent damping (internal friction), 1/(rad²·s).
    pub b2_damping: f64,
}

impl StringParams {
    /// Create string parameters for a given MIDI note.
    ///
    /// Uses piecewise log-linear interpolation from research data.
    pub fn for_midi_note(midi: u8) -> Self {
        let freq = 440.0 * 2.0_f64.powf((midi as f64 - 69.0) / 12.0);

        // B coefficient: piecewise exponential interpolation.
        // Reference: Conklin 1996, Fletcher & Rossing 1998.
        // A0(21): 0.00012, C4(60): 0.0012, C7(96): 0.04, C8(108): 0.10
        let b = if midi <= 60 {
            // Bass to mid: wound strings, B grows slowly
            let t = (midi as f64 - 21.0) / (60.0 - 21.0);
            0.00012 * (0.0012 / 0.00012_f64).powf(t)
        } else {
            // Mid to treble: plain strings, B grows faster
            let t = (midi as f64 - 60.0) / (108.0 - 60.0);
            0.0012 * (0.10 / 0.0012_f64).powf(t)
        };
        let b = b.clamp(1e-5, 0.2);

        // Damping coefficients for the loss filter.
        // g(f) = exp(-(b1 + b2*(2πf)²) / f0) per round trip.
        //
        // b1: frequency-independent (air/bearing losses).
        //   Exponential curve calibrated to real piano T60 measurements:
        //   A0 (MIDI 21): b1≈0.276 → T60≈25s
        //   C4 (MIDI 60): b1≈0.987 → T60≈7s
        //   C7 (MIDI 96): b1≈3.20  → T60≈2.2s
        //   k = ln(0.987/0.276) / (60-21) ≈ 0.0327
        //
        // b2: frequency-dependent (internal friction).
        //   Wound strings (bass) have more internal friction than plain (treble).
        //   Reduced C4 endpoint from 9e-9 to 2e-9 so that harmonics up to the
        //   8th decay at a rate much closer to the fundamental, giving natural
        //   brightness rather than the original over-darkened tone.
        //   A0 wound: 1e-7, C4 plain: 2e-9, C8 plain: 5e-11
        let b1 = 0.276 * (0.0327 * (midi as f64 - 21.0)).exp();
        let b2 = if midi <= 60 {
            let t = (midi as f64 - 21.0) / (60.0 - 21.0);
            1e-7 * (2e-9 / 1e-7_f64).powf(t)
        } else {
            let t = (midi as f64 - 60.0) / (108.0 - 60.0);
            2e-9 * (5e-11 / 2e-9_f64).powf(t)
        };

        Self {
            fundamental_hz: freq,
            b_coefficient: b,
            b1_damping: b1,
            b2_damping: b2,
        }
    }

    /// Create from explicit values.
    pub fn new(fundamental_hz: f64, b_coefficient: f64, b1_damping: f64, b2_damping: f64) -> Self {
        Self {
            fundamental_hz,
            b_coefficient,
            b1_damping,
            b2_damping,
        }
    }
}

/// A single DWGS stiff string.
///
/// Architecture:
/// ```text
///   Force injection
///       │
///   ┌───▼───────────────┐
///   │  Upper delay line  │ ──→ bridge end
///   └───────────────────┘         │
///                            loss filter
///                            dispersion
///                                 │
///   ┌───────────────────┐         │
///   │  Lower delay line  │ ◀──────┘  (inverted reflection)
///   └───────────────────┘
/// ```
///
/// The two delay lines model waves traveling in opposite directions.
/// At the bridge, the wave is filtered (loss + dispersion) and reflected
/// with inversion.
#[derive(Debug, Clone)]
pub struct StiffString {
    /// Upper rail (toward bridge).
    upper: DelayLine,
    /// Lower rail (from bridge, reflected).
    lower: DelayLine,
    /// Allpass chain for inharmonicity dispersion.
    dispersion: AllpassChain,
    /// Biquad loss filter (frequency-dependent damping).
    loss: Biquad,
    /// Lowpass at the nut end — models distributed string damping.
    /// Two cascaded biquads for 4th-order (-24dB/oct) rolloff.
    /// Critical for bass where the pulse is a tiny fraction of the delay.
    nut_filter_1: Biquad,
    nut_filter_2: Biquad,
    /// Strike point index (for force injection).
    strike_index: usize,
    /// Total delay length.
    delay_length: usize,
    /// Parameters.
    params: StringParams,
    /// Rail values read in `bridge_wave()`, consumed by `finish_sample()`.
    pending_upper_out: f64,
    pending_lower_out: f64,
}

impl StiffString {
    /// Create a new stiff string.
    ///
    /// - `params`: String parameters
    /// - `sample_rate`: Sample rate in Hz
    /// - `strike_ratio`: Hammer strike position (0.0-1.0, typically ~1/8)
    pub fn new(params: StringParams, sample_rate: f64, strike_ratio: f64) -> Self {
        // Total delay for fundamental: N = sr / f0
        // Split between upper and lower rails. The dispersion chain and
        // loss filter add some group delay, which is compensated by
        // shortening the delay lines.
        let total_delay = sample_rate / params.fundamental_hz;

        // Build dispersion chain first to know its group delay contribution
        let dispersion =
            AllpassChain::design_for_b(params.b_coefficient, params.fundamental_hz, sample_rate);

        // Compute actual group delay at the fundamental frequency
        let dispersion_delay = dispersion.group_delay_at(params.fundamental_hz, sample_rate);

        // Loss filter
        let loss = Biquad::loss_filter(
            params.b1_damping,
            params.b2_damping,
            params.fundamental_hz,
            sample_rate,
        );
        // Each biquad adds ~1 sample of group delay at low frequencies
        let filter_delay = 3.0; // loss + 2× nut filter

        // Compensate total delay for filter delays
        let net_delay = (total_delay - dispersion_delay - filter_delay).max(2.0);

        // Split delay between upper and lower rails.
        // Upper rail uses integer length; lower rail absorbs the fractional
        // remainder of net_delay via a Thiran allpass, giving sub-sample
        // pitch precision (especially audible above C5).
        let half = (net_delay / 2.0).max(1.0);
        let upper_len = half.floor() as usize;
        // Fractional delay: net_delay - upper_len includes both integer and
        // fractional parts. DelayLine::with_total_delay handles the split.
        let lower_frac_delay = (net_delay - upper_len as f64).max(1.0);
        let lower_int_len = lower_frac_delay.floor() as usize;

        let delay_length = upper_len + lower_int_len;
        // The loop delay covers a full round trip = TWO string lengths, so
        // a physical position of x·L maps to x·(loop/2) samples along a
        // rail. Scaling by the full loop doubles the effective strike
        // position (a 1/8 strike combs partial 4 instead of partial 8).
        let strike_index = ((strike_ratio * delay_length as f64 / 2.0).round() as usize)
            .clamp(1, upper_len.saturating_sub(1).max(1));

        // Nut-end lowpass (2 cascaded biquads = 4th order, -24dB/oct).
        // Models distributed damping at the string termination.
        // Because this filter is inside the feedback loop it is applied f0
        // times per second, so even a small per-trip attenuation compounds
        // quickly.  Higher nut_mult keeps the cutoff well above the audible
        // harmonic series, letting the loss filter (b1/b2) control decay.
        //
        //   Bass (A0, 27 Hz):  10×f0 = 275 Hz  — allows 4th partial ≥10s
        //   Mid  (C4, 262 Hz): 30×f0 = 7860 Hz — allows 8th partial ≥5s
        //   Treble (≥400 Hz):  30×f0 (Nyquist-capped) — minimal filtering
        let nut_mult = if params.fundamental_hz < 80.0 {
            10.0
        } else {
            30.0
        };
        let nut_cutoff = (nut_mult * params.fundamental_hz).min(sample_rate * 0.45);
        let nut_filter_1 = Biquad::lowpass(nut_cutoff, 0.707, sample_rate);
        let nut_filter_2 = Biquad::lowpass(nut_cutoff, 0.707, sample_rate);

        Self {
            upper: DelayLine::new(upper_len),
            lower: DelayLine::with_total_delay(lower_frac_delay),
            dispersion,
            loss,
            nut_filter_1,
            nut_filter_2,
            strike_index,
            delay_length,
            params,
            pending_upper_out: 0.0,
            pending_lower_out: 0.0,
        }
    }

    /// Inject force at the strike point and process one sample with a
    /// rigid (perfectly reflecting) bridge — the standalone-string path.
    ///
    /// `force`: Contact force from hammer (N). Converted to velocity
    /// impulse using string impedance Z = sqrt(T * ρ).
    ///
    /// Returns: Bridge output (upper rail at bridge end).
    ///
    /// Coupled operation (shared bridge across unison strings) uses the
    /// two-phase `bridge_wave()` / `finish_sample()` pair instead, so the
    /// junction can scatter waves *between* strings.
    #[inline]
    pub fn process_one(&mut self, force: f64) -> f64 {
        let a = self.bridge_wave();
        // Rigid bridge: reflect with inversion, no energy leaves.
        self.finish_sample(-a, force)
    }

    /// Phase 1 of a coupled sample: read both rails and return this
    /// string's outgoing bridge wave (after loss + dispersion filtering).
    /// Must be followed by exactly one `finish_sample()` call.
    #[inline]
    pub fn bridge_wave(&mut self) -> f64 {
        self.pending_upper_out = self.upper.read();
        // read() (not read_raw()): the lower rail carries the fractional
        // part of the loop delay via its Thiran allpass. Bypassing it
        // quantizes the pitch to integer samples — at C4 a 1-cent unison
        // detune is 0.095 samples, so all unison strings would collapse to
        // identical delays and phase-lock (no beat, no aftersound).
        self.pending_lower_out = self.lower.read();
        self.dispersion
            .process(self.loss.process(self.pending_upper_out))
    }

    /// Phase 2 of a coupled sample: accept the bridge-scattered wave
    /// (computed at the junction from ALL strings' outgoing waves), run
    /// the nut end, and inject the hammer force.
    ///
    /// Returns: raw upper-rail output at the bridge end for this sample.
    #[inline]
    pub fn finish_sample(&mut self, bridge_reflected: f64, force: f64) -> f64 {
        self.lower.write(bridge_reflected);

        // Nut junction: reflection with inversion + distributed damping filter
        let nut_filtered = self
            .nut_filter_2
            .process(self.nut_filter_1.process(self.pending_lower_out));
        self.upper.write(-nut_filtered);

        // Force injection at strike point (velocity impulse into both rails)
        if force.abs() > 1e-15 {
            // Convert force to velocity: Δv = F * dt / (2 * Z)
            // For waveguide, inject F / (2 * Z) into each rail
            // Simplified: use a normalized injection amplitude
            // Z ≈ sqrt(T * ρ) for this string, but we use a generic scale
            // that produces good results
            let injection = force * 1e-5; // Empirical scale factor
            self.upper
                .add_at(self.strike_index.min(self.upper.length() - 1), injection);
            self.lower.add_at(
                self.lower.length().saturating_sub(self.strike_index).max(0),
                injection,
            );
        }

        self.pending_upper_out
    }

    /// Read the string displacement at the strike point.
    ///
    /// Used by the hammer ODE to compute compression.
    #[inline]
    pub fn displacement_at_strike(&self) -> f64 {
        // Sum of upper and lower rail at the strike point
        let u = self
            .upper
            .read_at(self.strike_index.min(self.upper.length() - 1));
        let l = self
            .lower
            .read_at(self.lower.length().saturating_sub(self.strike_index).max(0));
        u + l
    }

    /// Get the delay length.
    pub fn delay_length(&self) -> usize {
        self.delay_length
    }

    /// Get the strike index.
    pub fn strike_index(&self) -> usize {
        self.strike_index
    }

    /// Get parameters.
    pub fn params(&self) -> &StringParams {
        &self.params
    }

    /// Reset all state.
    pub fn clear(&mut self) {
        self.upper.clear();
        self.lower.clear();
        self.dispersion.reset();
        self.loss.reset();
        self.nut_filter_1.reset();
        self.nut_filter_2.reset();
        self.pending_upper_out = 0.0;
        self.pending_lower_out = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_string_creation_c4() {
        let params = StringParams::for_midi_note(60); // C4
        let string = StiffString::new(params, 44100.0, 0.125);
        // C4 loop ≈ 168 samples, but the dispersion chain now carries a
        // large share of it (realized inharmonicity needs ~80 samples of
        // group delay at table B); the rails keep the remainder.
        assert!(
            string.delay_length() > 40 && string.delay_length() < 250,
            "delay_length = {}",
            string.delay_length()
        );
        assert!(
            // 0.125 × one-way; rails shrink when dispersion is large
            string.strike_index() > 2 && string.strike_index() < 21,
            "strike_index = {}",
            string.strike_index()
        );
    }

    #[test]
    fn test_string_decays() {
        let params = StringParams::new(440.0, 0.002, 1.0, 1.5e-8);
        let mut string = StiffString::new(params, 44100.0, 0.125);

        // Inject a single impulse
        string.process_one(100.0);

        // Run for a while and check that output decays
        let mut peak_early = 0.0_f64;
        let mut peak_late = 0.0_f64;

        for i in 0..44100 {
            let out = string.process_one(0.0);
            if i < 4410 {
                peak_early = peak_early.max(out.abs());
            }
            if i >= 40000 {
                peak_late = peak_late.max(out.abs());
            }
        }

        assert!(
            peak_early > peak_late * 2.0,
            "string should decay: early={peak_early:.6}, late={peak_late:.6}"
        );
    }

    #[test]
    fn test_string_produces_output() {
        let params = StringParams::for_midi_note(69); // A4
        let mut string = StiffString::new(params, 44100.0, 0.125);

        // Inject force and check for output
        let mut has_output = false;
        for i in 0..1000 {
            let force = if i == 0 { 50.0 } else { 0.0 };
            let out = string.process_one(force);
            if out.abs() > 1e-8 {
                has_output = true;
            }
        }

        assert!(
            has_output,
            "string should produce output after force injection"
        );
    }

    #[test]
    fn test_string_clear() {
        let params = StringParams::for_midi_note(60);
        let mut string = StiffString::new(params, 44100.0, 0.125);
        string.process_one(100.0);
        for _ in 0..100 {
            string.process_one(0.0);
        }
        string.clear();
        // After clear, should be silent
        let out = string.process_one(0.0);
        assert!(out.abs() < 1e-15, "should be silent after clear");
    }

    #[test]
    fn test_displacement_at_strike() {
        let params = StringParams::for_midi_note(60);
        let string = StiffString::new(params, 44100.0, 0.125);
        // Initially zero
        assert_eq!(string.displacement_at_strike(), 0.0);
    }
}

#[cfg(test)]
mod strike_geometry_tests {
    use super::*;

    /// Impulse-excite a string and return relative partial levels (dB).
    fn partial_mags(strike_ratio: f64) -> Vec<(usize, f64)> {
        // B below the dispersion-design threshold → empty allpass chain →
        // clean spatial geometry. (With a large lumped dispersion chain the
        // bridge-side half of the string is not addressable by rail taps,
        // warping comb positions — documented P1 limitation.)
        let params = StringParams::new(261.63, 1e-9, 0.37, 5.6e-10);
        let mut string = StiffString::new(params, 44_100.0, strike_ratio);
        let buf: Vec<f64> = (0..(5.0 * 44_100.0) as usize)
            .map(|i| string.process_one(if i == 0 { 100.0 } else { 0.0 }))
            .collect();
        phys_measure::partials::estimate_f0_b(&buf, 44_100.0, 60)
            .expect("impulse string is analyzable")
            .peaks
            .iter()
            .map(|p| (p.index, p.mag_db))
            .collect()
    }

    /// How suppressed partial n is versus its immediate neighbours.
    fn dip_db(mags: &[(usize, f64)], n: usize) -> f64 {
        let get = |k: usize| mags.iter().find(|(i, _)| *i == k).map(|(_, m)| *m);
        match (get(n - 1), get(n), get(n + 1)) {
            (Some(a), Some(b), Some(c)) => b - (a + c) / 2.0,
            // Peak so suppressed the tracker skipped it entirely.
            (_, None, _) => -60.0,
            _ => 0.0,
        }
    }

    /// The dispersion chain must REALIZE the requested inharmonicity, not
    /// gesture at it: the original heuristic delivered ~1.5% of the group
    /// delay swing B = 1e-3 requires, so every rendered note was measured
    /// as B ≈ 0 and calibration could not identify the parameter at all
    /// (C1 gate failure, 2026-07-11).
    #[test]
    fn dispersion_realizes_requested_inharmonicity() {
        for b_param in [3e-4, 1.2e-3] {
            let params = StringParams::new(261.63, b_param, 0.37, 5.6e-10);
            let mut string = StiffString::new(params, 44_100.0, 0.109);
            let buf: Vec<f64> = (0..(5.0 * 44_100.0) as usize)
                .map(|i| string.process_one(if i == 0 { 100.0 } else { 0.0 }))
                .collect();
            let est = phys_measure::partials::estimate_f0_b(&buf, 44_100.0, 60)
                .expect("impulse string is analyzable");
            let rel_err = (est.b_coefficient - b_param).abs() / b_param;
            assert!(
                rel_err < 0.30,
                "B = {b_param:.1e}: measured {:.3e} (rel err {rel_err:.2})",
                est.b_coefficient
            );
            let cents_f0 = 1200.0 * (est.f0_hz / 261.63).log2();
            assert!(
                cents_f0.abs() < 10.0,
                "B = {b_param:.1e}: f0 shifted {cents_f0:.1} cents"
            );
        }
    }

    /// The comb notch must sit at n ≈ 1/strike_ratio. Historically the
    /// index was scaled by the full loop delay (two string lengths), which
    /// doubled the effective position: a 1/8 strike notched partial 4.
    /// A ~1.5-sample constant offset from in-loop filter group delays
    /// remains (notch 7–8 for ratio 0.125); that bias is absorbed by
    /// calibrating strike_ratio itself, so the assertions here pin only
    /// the scale, not the exact notch index.
    #[test]
    fn strike_comb_matches_position_scale() {
        let quarter = partial_mags(0.25);
        assert!(
            dip_db(&quarter, 4) < -12.0,
            "strike at 1/4 must notch partial 4, dip = {:.1} dB",
            dip_db(&quarter, 4)
        );

        let eighth = partial_mags(0.125);
        assert!(
            dip_db(&eighth, 4) > -10.0,
            "strike at 1/8 must NOT notch partial 4, dip = {:.1} dB",
            dip_db(&eighth, 4)
        );
    }
}
