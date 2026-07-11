//! Sympathetic string resonance for piano sustain pedal.
//!
//! 12 resonators (one per pitch class, C–B), tuned to the C4 octave.
//! When the sustain pedal is active, the bridge signal weakly excites these
//! resonators, which contribute back to the bridge, creating the
//! characteristic resonance halo of a grand piano with the pedal down.
//!
//! Each resonator is a KS-style delay line + loss lowpass filter forming
//! a feedback loop. Coupling coefficients are small (~0.3–0.4%) to keep
//! the sympathetic resonance subtle and prevent instability.
//!
//! Reference: Déplacé et al. 2005, "Physical model of the piano"

use phys_core::biquad::Biquad;
use phys_core::delay_line::DelayLine;

/// Number of sympathetic resonators (one per pitch class).
const NUM_RESONATORS: usize = 12;

/// Pitch class frequencies in Hz (C4 octave: 261.63–493.88 Hz).
const PITCH_CLASS_FREQS: [f64; NUM_RESONATORS] = [
    261.63, // C4
    277.18, // C#4
    293.66, // D4
    311.13, // D#4
    329.63, // E4
    349.23, // F4
    369.99, // F#4
    392.00, // G4
    415.30, // G#4
    440.00, // A4
    466.16, // A#4
    493.88, // B4
];

/// Bridge signal to resonator excitation coefficient.
/// Real grand piano: ~0.3–1% of bridge energy transfers to free strings.
const COUPLING_IN: f64 = 0.0008;

/// Resonator output to bridge contribution coefficient.
const COUPLING_OUT: f64 = 0.0003;

/// Loss filter cutoff as multiple of resonator frequency.
/// 6× retains fundamental + first few overtones with moderate decay.
const LOSS_CUTOFF_RATIO: f64 = 6.0;

/// Per-sample loss factor applied to the feedback path in addition to the
/// loss filter.  Prevents DC / sub-audio accumulation that would occur with
/// the Butterworth lowpass alone (DC gain = 1.0, loop marginally stable).
/// 0.9998 per sample → T60 ≈ 7.8 s at any frequency: long enough for piano
/// sympathetic resonance, stable enough to prevent long-term DC drift.
const RESONATOR_LOSS: f64 = 0.9998;

/// Time in ms for resonator to decay to near-silence after pedal release.
const DAMPER_DECAY_MS: f64 = 50.0;

/// A single Karplus-Strong sympathetic string resonator.
struct SympResonator {
    delay_line: DelayLine,
    loss: Biquad,
    /// Feedback gain: 1.0 = free ringing, 0.0 = fully damped.
    envelope: f64,
    /// Per-sample decay coefficient when pedal is released.
    damper_decay: f64,
}

impl SympResonator {
    fn new(freq: f64, sample_rate: f64) -> Self {
        // Clamp loss cutoff below Nyquist
        let cutoff = (freq * LOSS_CUTOFF_RATIO).min(sample_rate * 0.4);
        // 1 - 1/(DAMPER_DECAY_MS * 0.001 * sr) → near-silence in ~50ms
        let damper_decay = 1.0 - 1.0 / (DAMPER_DECAY_MS * 0.001 * sample_rate);
        Self {
            delay_line: DelayLine::for_frequency(freq, sample_rate),
            loss: Biquad::lowpass(cutoff, 0.707, sample_rate),
            envelope: 0.0,
            damper_decay,
        }
    }

    /// Process one sample. Returns resonator output before COUPLING_OUT scaling.
    ///
    /// The delay line circulates the signal with loss applied and envelope-scaled
    /// feedback. When `envelope = 1.0` the string rings freely; when 0.0 it is
    /// fully damped.
    #[inline]
    fn process_one(&mut self, excitation: f64) -> f64 {
        let delayed = self.delay_line.read();
        // Apply loss, envelope-scale, and per-sample loss factor to prevent DC accumulation
        let filtered = self.loss.process(delayed) * self.envelope * RESONATOR_LOSS;
        self.delay_line.write(filtered + excitation * COUPLING_IN);
        filtered
    }

    fn reset(&mut self) {
        self.delay_line.clear();
        self.loss.reset();
        self.envelope = 0.0;
    }
}

/// 12 sympathetic string resonators (one per pitch class, C4 octave).
///
/// Activated by the sustain pedal: when active, the bridge signal weakly
/// excites all resonators; their summed output feeds back into the bridge
/// before the soundboard stage, creating the piano's sustain pedal halo.
pub struct SympatheticStrings {
    resonators: [SympResonator; NUM_RESONATORS],
    pedal_active: bool,
}

impl SympatheticStrings {
    /// Create resonators tuned to the 12 pitch classes (C4 octave).
    pub fn new(sample_rate: f64) -> Self {
        let resonators =
            std::array::from_fn(|i| SympResonator::new(PITCH_CLASS_FREQS[i], sample_rate));
        Self {
            resonators,
            pedal_active: false,
        }
    }

    /// Enable or disable the sustain pedal.
    ///
    /// On activation: all resonator envelopes are set to 1.0 (free ringing).
    /// On release: envelopes decay per-sample via `process_one`.
    pub fn set_pedal(&mut self, active: bool) {
        self.pedal_active = active;
        if active {
            for r in &mut self.resonators {
                r.envelope = 1.0;
            }
        }
    }

    /// Whether the sustain pedal is currently active.
    pub fn is_pedal_active(&self) -> bool {
        self.pedal_active
    }

    /// Process one sample.
    ///
    /// If pedal is active, resonators receive bridge excitation and their
    /// summed output (scaled by COUPLING_OUT) is returned.
    /// If pedal is off, resonator envelopes decay; silent resonators are skipped.
    #[inline]
    pub fn process_one(&mut self, bridge: f64) -> f64 {
        let mut out = 0.0;
        for r in &mut self.resonators {
            // Skip fully-decayed resonators when pedal is off
            if r.envelope < 1e-8 && !self.pedal_active {
                continue;
            }
            if !self.pedal_active {
                r.envelope *= r.damper_decay;
            }
            out += r.process_one(bridge);
        }
        out * COUPLING_OUT
    }

    /// Reset all resonator state (silence everything, deactivate pedal).
    pub fn reset(&mut self) {
        for r in &mut self.resonators {
            r.reset();
        }
        self.pedal_active = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_silent_without_pedal() {
        let mut symp = SympatheticStrings::new(44100.0);
        for _ in 0..1000 {
            let out = symp.process_one(1.0);
            assert_eq!(out, 0.0, "should be silent without pedal (envelope=0)");
        }
    }

    #[test]
    fn test_resonates_with_pedal() {
        // Scale-free assertion: the absolute energy depends on the product
        // COUPLING_IN × COUPLING_OUT (a tuning constant, ~2.4e-7 round
        // trip), so compare against the pedal-off case instead of a fixed
        // threshold that goes stale whenever the coupling is retuned.
        let energy_with_pedal = |pedal: bool| {
            let mut symp = SympatheticStrings::new(44100.0);
            symp.set_pedal(pedal);
            let mut energy = 0.0;
            for i in 0..4410 {
                let input = if i == 0 { 1.0 } else { 0.0 };
                let out = symp.process_one(input);
                energy += out * out;
            }
            energy
        };

        let on = energy_with_pedal(true);
        let off = energy_with_pedal(false);
        assert!(on > 0.0, "must resonate with pedal active");
        assert!(
            on > off * 100.0,
            "pedal must dominate: on={on:e}, off={off:e}"
        );
    }

    #[test]
    fn test_decays_after_pedal_off() {
        let mut symp = SympatheticStrings::new(44100.0);
        symp.set_pedal(true);

        // Excite with pseudo-noise for 0.1 s
        let mut rng: u64 = 0x1234_5678_DEAD_BEEF;
        for _ in 0..4410 {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let noise = (rng >> 33) as i32 as f64 / i32::MAX as f64;
            symp.process_one(noise);
        }

        symp.set_pedal(false);

        let mut energy_early = 0.0_f64;
        let mut energy_late = 0.0_f64;
        for i in 0..22050 {
            let out = symp.process_one(0.0);
            if i < 100 {
                energy_early += out * out;
            }
            if i > 20000 {
                energy_late += out * out;
            }
        }

        assert!(
            energy_late < energy_early * 0.01,
            "resonators should decay after pedal off: early={energy_early:.2e}, late={energy_late:.2e}"
        );
    }

    #[test]
    fn test_reset_silences() {
        let mut symp = SympatheticStrings::new(44100.0);
        symp.set_pedal(true);
        for _ in 0..1000 {
            symp.process_one(1.0);
        }
        symp.reset();
        assert!(!symp.is_pedal_active());
        let out = symp.process_one(1.0);
        assert_eq!(out, 0.0, "should be silent after reset");
    }
}
