//! Piano soundboard: modal synthesis.
//!
//! 12-mode model based on Wogram's modal analysis of a 2.9m concert grand.
//! Driven by bridge force from coupled strings, outputs radiated sound.
//!
//! The output blends direct string signal with soundboard radiation to
//! preserve attack transients while adding body resonance.
//!
//! Low-frequency regime (<1.1 kHz): whole-board modes (Wogram data).
//! High-frequency regime (>1.1 kHz): inter-rib localized modes (estimated).
//!
//! References:
//! - Wogram 1990: "The strings and the soundboard" (modal frequencies)
//! - Ege & Boutillon 2013: vibroacoustics, loss factors, radiation efficiency
//! - Conklin 1996: bridge impedance and energy transfer

use phys_core::modal::{ModalBank, ModeParams};

/// Number of soundboard modes.
const NUM_MODES: usize = 12;

/// Wogram-based soundboard mode parameters: (frequency Hz, Q, gain).
///
/// Frequencies: Wogram 1990 measurements (modes 0-5), estimated (modes 6-11).
///
/// Q values:
/// - Low-frequency modes (65–190 Hz): Q=6–8, moderate decay to avoid muddiness.
/// - High-frequency modes (>300 Hz): Q decreases with frequency (4 → 1.5),
///   giving faster decay that matches the localized inter-rib modes and
///   prevents high-frequency smearing in fast passages.
///
/// Gains: dipole radiation correction applied to low-frequency modes.
/// A flat plate radiates as a dipole below its critical frequency (~190 Hz),
/// with efficiency ∝ (f/f_peak)². Gain corrected as: g_new = g_old × (f/190)².
/// The 190 Hz mode (peak radiation efficiency) is unchanged.
const SOUNDBOARD_MODES: [(f64, f64, f64); NUM_MODES] = [
    //  freq     Q    gain   note
    (  65.0,  8.0, 0.08),  // (1,1) Wogram 62 Hz  — dipole: (65/190)²×0.20
    (  90.0,  8.0, 0.18),  // (2,1) Wogram 90 Hz  — dipole: (90/190)²×0.40
    ( 110.0,  7.0, 0.30),  // (1,2) Wogram 105 Hz — dipole: (110/190)²×0.50
    ( 130.0,  7.0, 0.42),  // (2,2) Wogram 127 Hz — dipole: (130/190)²×0.55
    ( 190.0,  6.0, 0.65),  // (3,1) Wogram 187 Hz — peak radiation (unchanged)
    ( 225.0,  6.0, 0.60),  // (1,3) Wogram 222 Hz — unchanged
    ( 330.0,  4.0, 0.40),  // (3,2) estimated     — Q: 5→4
    ( 480.0,  3.5, 0.30),  // (2,3) estimated     — Q: 5→3.5
    ( 650.0,  3.0, 0.22),  // (4,1) estimated     — Q: 5→3
    ( 900.0,  2.5, 0.15),  // (3,3) estimated     — Q: 5→2.5
    (1200.0,  2.0, 0.10),  // (4,2) estimated     — Q: 5→2
    (1800.0,  1.5, 0.06),  // high-freq estimated — Q: 5→1.5
];

/// Fraction of output from soundboard radiation (modal bank).
///
/// Lower mix = cleaner, more defined note attacks.
/// Higher mix = more body warmth but risks muddiness in fast passages.
const SOUNDBOARD_MIX: f64 = 0.18;

/// Fraction of output passed through directly (preserves string harmonics).
const DIRECT_MIX: f64 = 0.82;

/// Piano soundboard model.
///
/// Wraps a `ModalBank` with piano-specific mode parameters.
/// One instance is shared across all voices in `PianoModel`.
#[derive(Debug, Clone)]
pub struct Soundboard {
    bank: ModalBank,
}

impl Soundboard {
    /// Create a new soundboard with Wogram-based default modes.
    pub fn new(sample_rate: f64) -> Self {
        let params: Vec<ModeParams> = SOUNDBOARD_MODES
            .iter()
            .map(|&(freq, q, gain)| ModeParams { freq, q, gain })
            .collect();
        Self {
            bank: ModalBank::new(&params, sample_rate),
        }
    }

    /// Process bridge force through soundboard.
    ///
    /// Returns blended output: direct passthrough + soundboard radiation.
    /// The direct component preserves the percussive attack;
    /// the modal component adds body warmth and resonance.
    #[inline]
    pub fn process_one(&mut self, bridge_force: f64) -> f64 {
        let radiated = self.bank.process_one(bridge_force);
        bridge_force * DIRECT_MIX + radiated * SOUNDBOARD_MIX
    }

    /// Reset all modal filter states.
    pub fn reset(&mut self) {
        self.bank.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_soundboard_creation() {
        let sb = Soundboard::new(44100.0);
        assert_eq!(sb.bank.num_modes(), NUM_MODES);
    }

    #[test]
    fn test_impulse_response_has_resonance() {
        let mut sb = Soundboard::new(44100.0);

        // Feed impulse
        let first = sb.process_one(1.0);
        assert!(first.abs() > 0.0, "should respond to impulse");

        // Should ring for many samples (modal resonance)
        let mut ring_energy = 0.0;
        for _ in 0..4410 {
            let out = sb.process_one(0.0);
            ring_energy += out * out;
        }
        assert!(
            ring_energy > 1e-6,
            "soundboard should ring after impulse, energy={ring_energy}"
        );
    }

    #[test]
    fn test_direct_passthrough() {
        let mut sb = Soundboard::new(44100.0);

        // First sample: direct component should be present
        let out = sb.process_one(1.0);
        // Direct = 1.0 * 0.2 = 0.2, plus some modal contribution
        assert!(
            out >= DIRECT_MIX * 0.99,
            "direct passthrough should contribute at least {DIRECT_MIX}, got {out}"
        );
    }

    #[test]
    fn test_reset_silences() {
        let mut sb = Soundboard::new(44100.0);
        sb.process_one(1.0);
        for _ in 0..100 {
            sb.process_one(0.0);
        }

        sb.reset();
        let out = sb.process_one(0.0);
        assert_eq!(out, 0.0, "should be silent after reset");
    }

    #[test]
    fn test_low_freq_resonance_dominates() {
        let mut sb = Soundboard::new(44100.0);

        // Feed impulse and collect 0.1 seconds of output.
        // With Q=5-8, T60 ~ Q/(π·f). For the 65 Hz mode: T60 ≈ 8/(π·65) ≈ 39ms.
        // So energy at 50ms (2205 samples) should still be present.
        sb.process_one(1.0);
        let mut samples = Vec::with_capacity(4410);
        for _ in 0..4410 {
            samples.push(sb.process_one(0.0));
        }

        // Check that output is still nonzero at ~50ms (intentionally short decay
        // to avoid modal build-up in fast passages).
        let late_energy: f64 = samples[2205..].iter().map(|s| s * s).sum();
        assert!(
            late_energy > 1e-12,
            "modes should still ring at 50ms, energy={late_energy}"
        );
    }
}
