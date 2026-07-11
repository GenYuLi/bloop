//! Modal decomposition for soundboard/body resonance.
//!
//! A `ModalBank` is a parallel array of bandpass resonators, each with
//! independent frequency, Q, and gain. Input is routed to all modes
//! simultaneously; outputs are summed.
//!
//! Computational cost: ~9 FLOPs × N_modes per sample.
//!
//! References:
//! - Bensa et al. 2003: soundboard modal analysis
//! - Bank & Zambon 2010: modal-based real-time piano
//! - Wogram 1990: modal analysis of piano soundboard

use crate::biquad::Biquad;

/// Parameters for a single resonant mode.
#[derive(Debug, Clone, Copy)]
pub struct ModeParams {
    /// Resonant frequency in Hz.
    pub freq: f64,
    /// Quality factor (higher Q = narrower bandwidth, longer ring).
    pub q: f64,
    /// Gain (amplitude scaling for this mode's contribution).
    pub gain: f64,
}

/// A single resonant mode: bandpass biquad + gain.
#[derive(Debug, Clone)]
struct Mode {
    filter: Biquad,
    gain: f64,
}

/// Parallel bank of resonant modes for soundboard/body modeling.
///
/// Each mode is a bandpass biquad filter. The input signal (e.g. bridge force)
/// drives all modes in parallel; the sum of mode outputs approximates the
/// radiated sound of the resonant body.
///
/// # Example
/// ```
/// use phys_core::modal::{ModalBank, ModeParams};
///
/// let modes = [
///     ModeParams { freq: 100.0, q: 20.0, gain: 1.0 },
///     ModeParams { freq: 200.0, q: 15.0, gain: 0.7 },
/// ];
/// let mut bank = ModalBank::new(&modes, 44100.0);
/// let out = bank.process_one(1.0); // impulse excitation
/// ```
#[derive(Debug, Clone)]
pub struct ModalBank {
    modes: Vec<Mode>,
}

impl ModalBank {
    /// Create a modal bank from mode parameters.
    pub fn new(params: &[ModeParams], sample_rate: f64) -> Self {
        let modes = params
            .iter()
            .map(|p| Mode {
                filter: Biquad::bandpass(p.freq, p.q, sample_rate),
                gain: p.gain,
            })
            .collect();
        Self { modes }
    }

    /// Process one sample through all modes in parallel, returning summed output.
    #[inline]
    pub fn process_one(&mut self, input: f64) -> f64 {
        let mut output = 0.0;
        for mode in &mut self.modes {
            output += mode.filter.process(input) * mode.gain;
        }
        output
    }

    /// Number of modes in the bank.
    pub fn num_modes(&self) -> usize {
        self.modes.len()
    }

    /// Reset all filter states to zero.
    pub fn reset(&mut self) {
        for mode in &mut self.modes {
            mode.filter.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_bank() {
        let mut bank = ModalBank::new(&[], 44100.0);
        assert_eq!(bank.num_modes(), 0);
        assert_eq!(bank.process_one(1.0), 0.0);
    }

    #[test]
    fn test_single_mode_impulse_response() {
        let modes = [ModeParams {
            freq: 440.0,
            q: 50.0,
            gain: 1.0,
        }];
        let mut bank = ModalBank::new(&modes, 44100.0);

        // Impulse excitation
        let first = bank.process_one(1.0);
        assert!(first.abs() > 0.0, "should respond to impulse");

        // Should ring (not immediately decay to zero)
        let mut has_ring = false;
        for _ in 0..4410 {
            let out = bank.process_one(0.0);
            if out.abs() > 1e-6 {
                has_ring = true;
            }
        }
        assert!(has_ring, "Q=50 mode should ring for many samples");
    }

    #[test]
    fn test_multi_mode_sums() {
        let modes = [
            ModeParams {
                freq: 100.0,
                q: 20.0,
                gain: 1.0,
            },
            ModeParams {
                freq: 200.0,
                q: 15.0,
                gain: 0.5,
            },
            ModeParams {
                freq: 300.0,
                q: 10.0,
                gain: 0.3,
            },
        ];
        let mut bank = ModalBank::new(&modes, 44100.0);
        assert_eq!(bank.num_modes(), 3);

        // Impulse should produce output from all modes
        let out = bank.process_one(1.0);
        assert!(out.abs() > 0.0);
    }

    #[test]
    fn test_high_q_rings_longer_than_low_q() {
        let mut high_q = ModalBank::new(
            &[ModeParams {
                freq: 440.0,
                q: 100.0,
                gain: 1.0,
            }],
            44100.0,
        );
        let mut low_q = ModalBank::new(
            &[ModeParams {
                freq: 440.0,
                q: 5.0,
                gain: 1.0,
            }],
            44100.0,
        );

        // Impulse
        high_q.process_one(1.0);
        low_q.process_one(1.0);

        // Skip 4000 samples (~91ms) — Q=5 decay time ~3.6ms, fully decayed
        for _ in 0..4000 {
            high_q.process_one(0.0);
            low_q.process_one(0.0);
        }

        // Measure energy in next 2000 samples — Q=100 should still ring
        let mut high_energy = 0.0;
        let mut low_energy = 0.0;
        for _ in 0..2000 {
            let h = high_q.process_one(0.0);
            let l = low_q.process_one(0.0);
            high_energy += h * h;
            low_energy += l * l;
        }

        assert!(
            high_energy > low_energy * 100.0,
            "Q=100 should still ring while Q=5 is silent: high={high_energy:.8}, low={low_energy:.8}"
        );
    }

    #[test]
    fn test_reset_silences() {
        let modes = [ModeParams {
            freq: 440.0,
            q: 50.0,
            gain: 1.0,
        }];
        let mut bank = ModalBank::new(&modes, 44100.0);

        bank.process_one(1.0);
        for _ in 0..100 {
            bank.process_one(0.0);
        }

        bank.reset();
        let out = bank.process_one(0.0);
        assert_eq!(out, 0.0, "should be silent after reset");
    }

    #[test]
    fn test_gain_scales_output() {
        let mut gain1 = ModalBank::new(
            &[ModeParams {
                freq: 440.0,
                q: 20.0,
                gain: 1.0,
            }],
            44100.0,
        );
        let mut gain05 = ModalBank::new(
            &[ModeParams {
                freq: 440.0,
                q: 20.0,
                gain: 0.5,
            }],
            44100.0,
        );

        let out1 = gain1.process_one(1.0);
        let out05 = gain05.process_one(1.0);

        assert!(
            (out05 - out1 * 0.5).abs() < 1e-10,
            "gain=0.5 should produce half the output: out1={out1}, out05={out05}"
        );
    }
}
