//! Calibration CLI (design C0.6).
//!
//! Self-calibration gate (Phase C1):
//!   calibrate self-test [--midi 60] [--budget 1500]
//!
//! Real calibration against Salamander references (Phase C2, coarse):
//!   calibrate note --midi 60 --layers 2,8,14 [--budget 2000]
//!       [--features-dir crates/phys-piano/reference/salamander_features]
//!       [--out-dir test_output/calib]

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};

use phys_calib::loss::{NoteTarget, calibration_loss};
use phys_calib::optimize::{CalibConfig, minimize, minimize_from};
use phys_calib::param_space::{NUM_PARAMS, PARAM_SPECS, decode, encode, to_note_params};
use phys_measure::partials::{NoteAnalysis, PartialWeights, analyze_note};
use phys_piano::piano::{params_for_note, render_note_raw};

const SAMPLE_RATE: f64 = 44_100.0;

/// Salamander is 16 velocity layers over MIDI 1–127.
fn layer_to_velocity(layer: u8) -> u8 {
    ((layer as f64) * 127.0 / 16.0).round().clamp(1.0, 127.0) as u8
}

/// Salamander main samples ring undamped to silence, so candidates must
/// hold the key for the whole analysis window (a shorter hold would fire
/// the damper mid-comparison and corrupt every T60 feature).
const RENDER_HOLD_SECS: f64 = 10.0;

/// Ground-truth for the self-test, in PHYSICAL units so the tested
/// instance stays fixed when the search box changes. Run 10 lesson: the
/// truth used to be a normalized vector, so widening the box silently
/// moved it to a different, harder instance (detune 1.8 → 4.8 cents) and
/// the gate failed for the wrong reason. These are the run-8/9
/// proven-recoverable values (old normalized vector decoded in the
/// pre-widening box).
const SELF_TEST_TRUTH_PHYS: [f64; NUM_PARAMS] = [
    1.819_70e9,  // hammer_stiffness
    3.26,        // hammer_exponent
    0.115,       // strike_ratio
    1.050_71e-3, // b_coefficient
    0.367_623,   // b1_damping
    1.258_93e-8, // b2_damping
    1.8,         // detune_cents
    1_517.16,    // bridge_ratio
    1.096_48,    // output_gain
    28.0,        // preemph_gain_db
];

/// Frequency-domain dimensions the C1 gate requires within 5%: B and
/// detune. The decay-shaping triangle (b1, b2, bridge_ratio) is
/// individually degenerate — run 8 evidence: 23%/99%/20% parameter errors
/// while the per-partial T60 profile agreed to 1.7% — so decay recovery
/// is gated on the EFFECTIVE decay curve instead (see
/// `T60_PROFILE_GATE`), matching the ear-relevant feature.
const IDENTIFIABLE: [usize; 2] = [3, 6];

/// Gate on mean |ln(T60_best/T60_truth)| across all paired partials.
const T60_PROFILE_GATE: f64 = 0.10;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str);
    let get = |flag: &str| -> Option<String> {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let budget: usize = get("--budget").and_then(|s| s.parse().ok()).unwrap_or(1500);
    let midi: u8 = get("--midi").and_then(|s| s.parse().ok()).unwrap_or(60);

    match mode {
        Some("self-test") => self_test(midi, budget),
        Some("note") => {
            let layers: Vec<u8> = get("--layers")
                .unwrap_or_else(|| "2,8,14".into())
                .split(',')
                .filter_map(|s| s.trim().parse().ok())
                .collect();
            let features_dir = PathBuf::from(
                get("--features-dir")
                    .unwrap_or_else(|| "crates/phys-piano/reference/salamander_features".into()),
            );
            let out_dir =
                PathBuf::from(get("--out-dir").unwrap_or_else(|| "test_output/calib".into()));
            calibrate_note(midi, &layers, budget, &features_dir, &out_dir)
        }
        _ => {
            eprintln!("usage: calibrate self-test|note [--midi N] [--layers 2,8,14] [--budget N]");
            ExitCode::FAILURE
        }
    }
}

/// Phase C1: render a fake reference from known parameters and check the
/// optimizer recovers them. Must pass before touching real recordings.
fn self_test(midi: u8, budget: usize) -> ExitCode {
    println!("== C1 self-calibration gate: midi {midi}, budget {budget} ==");
    let truth_phys = SELF_TEST_TRUTH_PHYS;

    let table_f0 = params_for_note(midi).string_params.fundamental_hz;
    let targets: Vec<NoteTarget> = [2u8, 8, 14]
        .iter()
        .map(|&layer| {
            let velocity = layer_to_velocity(layer);
            let (params, gain) = to_note_params(&truth_phys, midi, table_f0);
            let mut buf =
                render_note_raw(midi, velocity, RENDER_HOLD_SECS, 0.0, SAMPLE_RATE, &params);
            for s in &mut buf {
                *s *= gain;
            }
            let reference = analyze_note(&buf, SAMPLE_RATE, midi, velocity)
                .expect("truth params must render an analyzable note");
            NoteTarget {
                midi,
                midi_velocity: velocity,
                reference,
                render_f0_hz: table_f0,
                duration_secs: RENDER_HOLD_SECS,
                tail_secs: 0.0,
            }
        })
        .collect();

    let result = run_optimizer(&targets, budget);
    let best_phys = decode(&result.best_x);

    println!(
        "\n{:<18} {:>12} {:>12} {:>8}  gate",
        "param", "truth", "recovered", "err%"
    );
    let mut gate_pass = true;
    for i in 0..NUM_PARAMS {
        let err = ((best_phys[i] - truth_phys[i]) / truth_phys[i].abs().max(1e-12)).abs() * 100.0;
        let gated = IDENTIFIABLE.contains(&i);
        if gated && err > 5.0 {
            gate_pass = false;
        }
        println!(
            "{:<18} {:>12.5e} {:>12.5e} {:>7.2}%  {}",
            PARAM_SPECS[i].name,
            truth_phys[i],
            best_phys[i],
            err,
            if gated {
                if err <= 5.0 { "PASS" } else { "FAIL" }
            } else {
                "info"
            },
        );
    }
    // Effective decay-curve agreement: the b1/b2/bridge triangle is
    // degenerate in individual values (C1 lab notes), but loss-equivalent
    // combinations must still reproduce the per-partial T60 PROFILE. This
    // measures what the ear-relevant feature actually recovered.
    let mut t60_err_sum = 0.0;
    let mut t60_err_n = 0usize;
    for t in &targets {
        let (params, gain) = to_note_params(&best_phys, t.midi, t.render_f0_hz);
        let mut buf = render_note_raw(
            t.midi,
            t.midi_velocity,
            RENDER_HOLD_SECS,
            0.0,
            SAMPLE_RATE,
            &params,
        );
        for s in &mut buf {
            *s *= gain;
        }
        if let Ok(analysis) = analyze_note(&buf, SAMPLE_RATE, t.midi, t.reference.velocity) {
            for r in &t.reference.partials {
                if let Some(a) = analysis.partials.iter().find(|a| a.index == r.index) {
                    t60_err_sum += (a.t60_prompt / r.t60_prompt).ln().abs();
                    t60_err_n += 1;
                }
            }
        }
    }
    let t60_profile_err = t60_err_sum / t60_err_n.max(1) as f64;
    let profile_pass = t60_profile_err < T60_PROFILE_GATE;
    println!(
        "\ndecay-profile agreement: mean |ln(T60 ratio)| = {t60_profile_err:.4} over {t60_err_n} partials (gate < {T60_PROFILE_GATE}: {})",
        if profile_pass { "PASS" } else { "FAIL" }
    );

    println!(
        "best loss {:.6} after {} evals (truth loss = 0 by construction)",
        result.best_loss, result.evals
    );
    let all_pass = gate_pass && profile_pass;
    println!("gate: {}", if all_pass { "PASS" } else { "FAIL" });
    if all_pass {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Phase C2 (coarse): calibrate one note against Salamander references.
fn calibrate_note(
    midi: u8,
    layers: &[u8],
    budget: usize,
    features_dir: &PathBuf,
    out_dir: &PathBuf,
) -> ExitCode {
    println!("== C2 calibration: midi {midi}, layers {layers:?}, budget {budget} ==");
    let mut targets = Vec::new();
    for &layer in layers {
        let path = features_dir.join(format!("midi{midi:03}_vel{layer}.json"));
        let json = match std::fs::read_to_string(&path) {
            Ok(j) => j,
            Err(e) => {
                eprintln!("cannot read {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        };
        let reference: NoteAnalysis = serde_json::from_str(&json).expect("valid feature JSON");
        targets.push(NoteTarget {
            midi,
            midi_velocity: layer_to_velocity(layer),
            render_f0_hz: reference.f0_hz,
            reference,
            duration_secs: RENDER_HOLD_SECS,
            tail_secs: 0.0,
        });
    }

    // Baseline: the current hand-tuned tables, expressed in the search space.
    let table = params_for_note(midi);
    let baseline_phys = [
        table.hammer_params.stiffness,
        table.hammer_params.exponent,
        table.hammer_params.strike_ratio,
        table.string_params.b_coefficient,
        table.string_params.b1_damping,
        table.string_params.b2_damping,
        table.detune_cents,
        table.bridge_ratio,
        1.0,
        table.preemph_gain_db,
    ];
    let baseline_x = encode(&baseline_phys);
    let weights = PartialWeights::default();
    let baseline_loss = calibration_loss(&baseline_x, &targets, SAMPLE_RATE, &weights);
    println!("baseline (hand-tuned table) loss: {baseline_loss:.4}");

    let result = run_optimizer(&targets, budget);
    let best_phys = decode(&result.best_x);

    println!("\n{:<18} {:>12} {:>12}", "param", "table", "calibrated");
    for i in 0..NUM_PARAMS {
        println!(
            "{:<18} {:>12.5e} {:>12.5e}",
            PARAM_SPECS[i].name, baseline_phys[i], best_phys[i]
        );
    }
    println!(
        "\nloss: baseline {baseline_loss:.4} → calibrated {:.4} ({:.1}% improvement, {} evals)",
        result.best_loss,
        (1.0 - result.best_loss / baseline_loss) * 100.0,
        result.evals
    );

    // Deliverables: params JSON + before/after listening WAVs per layer.
    std::fs::create_dir_all(out_dir).expect("create out dir");
    let report = serde_json::json!({
        "midi": midi,
        "layers": layers,
        "budget": budget,
        "baseline_loss": baseline_loss,
        "calibrated_loss": result.best_loss,
        "evals": result.evals,
        "params": PARAM_SPECS.iter().zip(&best_phys)
            .map(|(s, v)| (s.name, *v)).collect::<std::collections::BTreeMap<_, _>>(),
        "x_norm": result.best_x,
    });
    let report_path = out_dir.join(format!("midi{midi:03}_calibrated.json"));
    std::fs::write(&report_path, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    println!("wrote {}", report_path.display());

    for (label, phys) in [("before", &baseline_phys), ("after", &best_phys)] {
        for t in &targets {
            let (params, gain) = to_note_params(phys, midi, t.render_f0_hz);
            let mut buf = render_note_raw(
                midi,
                t.midi_velocity,
                RENDER_HOLD_SECS,
                0.0,
                SAMPLE_RATE,
                &params,
            );
            for s in &mut buf {
                *s *= gain;
            }
            write_wav_normalized(
                &out_dir.join(format!(
                    "midi{midi:03}_vel{}_{label}.wav",
                    t.reference.velocity
                )),
                &buf,
            );
        }
    }
    println!(
        "wrote before/after WAVs to {} (peak-normalized listening copies)",
        out_dir.display()
    );
    ExitCode::SUCCESS
}

/// Fraction of the eval budget spent on the coarse restart stage; the rest
/// polishes the winner with a small step size (design §6.3 two-stage).
const COARSE_BUDGET_FRACTION: f64 = 0.7;
const REFINE_SIGMA: f64 = 0.08;

fn run_optimizer(targets: &[NoteTarget], budget: usize) -> phys_calib::optimize::OptimizeResult {
    let weights = PartialWeights::default();
    let evals = AtomicUsize::new(0);
    let objective = |x: &[f64]| {
        let n = evals.fetch_add(1, Ordering::Relaxed);
        let loss = calibration_loss(x, targets, SAMPLE_RATE, &weights);
        if n % 100 == 0 {
            eprintln!("  eval {n}: loss {loss:.4}");
        }
        loss
    };

    let coarse = minimize(
        &objective,
        NUM_PARAMS,
        &CalibConfig {
            budget: (budget as f64 * COARSE_BUDGET_FRACTION) as usize,
            ..CalibConfig::default()
        },
    );
    eprintln!(
        "  coarse stage done: loss {:.4} after {} evals, refining...",
        coarse.best_loss, coarse.evals
    );

    let refined = minimize_from(
        &objective,
        &coarse.best_x,
        &CalibConfig {
            budget: budget.saturating_sub(coarse.evals).max(1),
            sigma0: REFINE_SIGMA,
            ..CalibConfig::default()
        },
    );

    let total_evals = coarse.evals + refined.evals;
    let mut best = if refined.best_loss < coarse.best_loss {
        refined
    } else {
        coarse
    };
    best.evals = total_evals;
    best
}

/// Peak-normalized 16-bit WAV for listening (raw levels are arbitrary).
fn write_wav_normalized(path: &std::path::Path, buf: &[f64]) {
    let peak = buf.iter().map(|s| s.abs()).fold(1e-12, f64::max);
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).expect("create wav");
    for &s in buf {
        writer
            .write_sample((s / peak * 0.9 * i16::MAX as f64) as i16)
            .expect("write sample");
    }
    writer.finalize().expect("finalize wav");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_test_truth_is_strictly_interior_in_current_box() {
        // The truth is defined in physical units precisely so that box
        // changes cannot move it; this guard makes sure a future box
        // change cannot strand it on (or outside) a bound either.
        let x = encode(&SELF_TEST_TRUTH_PHYS);
        for (i, &v) in x.iter().enumerate() {
            assert!(
                v > 0.02 && v < 0.98,
                "{} encodes to {v:.3} — truth too close to a bound",
                PARAM_SPECS[i].name
            );
        }
    }
}
