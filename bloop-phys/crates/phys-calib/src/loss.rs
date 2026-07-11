//! Calibration loss: normalized parameter vector → weighted feature
//! distance to reference analyses (calibration design §5).
//!
//! Joint across velocity layers: one parameter vector must explain all
//! layers at once, otherwise the hammer parameters degrade into a lookup
//! table (design §5.2). The perceptual (Zimtohrli) term is deferred —
//! coarse calibration runs on the partial loss alone (Phase Z decision).

use phys_measure::partials::{NoteAnalysis, PartialWeights, analyze_note, partial_distance};
use phys_piano::piano::render_note_raw;

use rayon::prelude::*;

use crate::param_space::{NUM_PARAMS, clamp_penalty, decode, to_note_params};

/// Loss charged when a candidate renders something unanalyzable (silence,
/// blowup): large enough to rank last, finite so ranking stays total.
pub const RENDER_FAILURE_PENALTY: f64 = 1e3;

/// One reference to fit against (a note at one velocity layer).
#[derive(Debug, Clone)]
pub struct NoteTarget {
    pub midi: u8,
    /// MIDI velocity used when rendering the candidate.
    pub midi_velocity: u8,
    /// Reference features (from Salamander or a self-test render).
    pub reference: NoteAnalysis,
    /// Fundamental used to render candidates. For real calibration this is
    /// `reference.f0_hz` (design §4.1: f0 comes from the measurement, not
    /// the optimizer); kept separate so self-tests can render with exactly
    /// the f0 that generated their reference.
    pub render_f0_hz: f64,
    /// Render length: key held then released.
    pub duration_secs: f64,
    pub tail_secs: f64,
}

/// Full calibration loss for one candidate vector, summed over targets
/// (velocity layers render independently → rayon).
pub fn calibration_loss(
    x_norm: &[f64],
    targets: &[NoteTarget],
    sample_rate: f64,
    weights: &PartialWeights,
) -> f64 {
    debug_assert_eq!(x_norm.len(), NUM_PARAMS);
    let phys = decode(x_norm);

    let feature_loss: f64 = targets
        .par_iter()
        .map(|t| {
            let (params, gain) = to_note_params(&phys, t.midi, t.render_f0_hz);
            let mut buf = render_note_raw(
                t.midi,
                t.midi_velocity,
                t.duration_secs,
                t.tail_secs,
                sample_rate,
                &params,
            );
            for s in &mut buf {
                *s *= gain;
            }
            match analyze_note(&buf, sample_rate, t.midi, t.reference.velocity) {
                Ok(analysis) => partial_distance(&t.reference, &analysis, weights),
                Err(_) => RENDER_FAILURE_PENALTY,
            }
        })
        .sum();

    clamp_penalty(x_norm) + feature_loss
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a self-consistent target by rendering with known parameters.
    fn self_target(x_norm: &[f64], midi: u8, velocity: u8) -> NoteTarget {
        let phys = decode(x_norm);
        let table_f0 = phys_piano::piano::params_for_note(midi)
            .string_params
            .fundamental_hz;
        let (params, gain) = to_note_params(&phys, midi, table_f0);
        let mut buf = render_note_raw(midi, velocity, 1.0, 1.0, 44_100.0, &params);
        for s in &mut buf {
            *s *= gain;
        }
        let reference = analyze_note(&buf, 44_100.0, midi, velocity).unwrap();
        NoteTarget {
            midi,
            midi_velocity: velocity,
            reference,
            render_f0_hz: table_f0,
            duration_secs: 1.0,
            tail_secs: 1.0,
        }
    }

    #[test]
    fn loss_is_zero_at_the_generating_parameters() {
        // Determinism end-to-end: rendering with the exact parameters that
        // produced the reference reproduces it feature-for-feature.
        let x_true = [0.5; NUM_PARAMS];
        let target = self_target(&x_true, 60, 80);
        let loss = calibration_loss(&x_true, &[target], 44_100.0, &PartialWeights::default());
        assert_eq!(loss, 0.0, "identical render must give exactly zero loss");
    }

    #[test]
    fn loss_grows_away_from_the_truth() {
        let x_true = [0.5; NUM_PARAMS];
        let target = self_target(&x_true, 60, 80);
        let targets = [target];
        let w = PartialWeights::default();
        let at_truth = calibration_loss(&x_true, &targets, 44_100.0, &w);

        let mut x_off = x_true;
        x_off[4] += 0.15; // b1_damping off by a log-scale step
        let off_truth = calibration_loss(&x_off, &targets, 44_100.0, &w);
        assert!(
            off_truth > at_truth + 0.05,
            "perturbed loss {off_truth} must exceed truth loss {at_truth}"
        );
    }
}
