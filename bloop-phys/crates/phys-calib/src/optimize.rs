//! CMA-ES outer loop (calibration design §6).

use cmaes::{CMAESOptions, DVector};

/// CMA-ES run configuration.
#[derive(Debug, Clone, Copy)]
pub struct CalibConfig {
    /// Maximum objective evaluations.
    pub budget: usize,
    /// Initial step size in normalized space (design: 0.25 = a quarter of
    /// each parameter's range).
    pub sigma0: f64,
    /// RNG seed — candidate evaluation is deterministic, so a fixed seed
    /// makes the whole calibration reproducible.
    pub seed: u64,
}

impl Default for CalibConfig {
    fn default() -> Self {
        Self {
            budget: 3000,
            sigma0: 0.25,
            seed: 0xB100_5EED,
        }
    }
}

/// Result of one optimization run.
#[derive(Debug, Clone)]
pub struct OptimizeResult {
    pub best_x: Vec<f64>,
    pub best_loss: f64,
    pub evals: usize,
}

/// Restart schedule (poor man's BIPOP, calibration design §6.1): the
/// calibration loss is multimodal — model-selection discontinuities in the
/// knee features create basins — so a single run stalls in local minima.
/// Alternate default and enlarged populations across restarts; larger
/// populations explore more globally at the cost of slower refinement.
const RESTART_POP_MULTIPLIERS: [usize; 4] = [1, 4, 1, 4];

/// Minimize `f` over `dims` dimensions starting from the centre of the
/// normalized cube, with restarts. Population size per restart follows
/// Hansen's default λ = 4 + ⌊3·ln(n)⌋ times the schedule multiplier; the
/// eval budget is split evenly across restarts and the best result wins.
pub fn minimize(f: impl Fn(&[f64]) -> f64 + Sync, dims: usize, cfg: &CalibConfig) -> OptimizeResult {
    let objective = |x: &DVector<f64>| f(x.as_slice());
    let default_pop = 4 + (3.0 * (dims as f64).ln()).floor() as usize;
    let per_restart_budget = (cfg.budget / RESTART_POP_MULTIPLIERS.len()).max(1);

    let mut best: Option<OptimizeResult> = None;
    let mut total_evals = 0usize;
    for (i, &mult) in RESTART_POP_MULTIPLIERS.iter().enumerate() {
        let mut state = CMAESOptions::new(vec![0.5; dims], cfg.sigma0)
            .max_function_evals(per_restart_budget)
            .population_size(default_pop * mult)
            .seed(cfg.seed.wrapping_add(i as u64))
            .build(&objective)
            .expect("valid CMA-ES options");

        // Population members evaluate concurrently (rayon); sampling stays
        // on this thread and the objective is pure, so results are
        // identical to the serial path — see same_seed_gives_identical_results.
        let result = state.run_parallel();
        total_evals += state.function_evals();
        let Some(run_best) = result.overall_best else {
            continue;
        };
        if best.as_ref().is_none_or(|b| run_best.value < b.best_loss) {
            best = Some(OptimizeResult {
                best_x: run_best.point.as_slice().to_vec(),
                best_loss: run_best.value,
                evals: 0,
            });
        }
    }

    let mut result = best.expect("at least one restart evaluated");
    result.evals = total_evals;
    result
}

/// Single CMA-ES run from an explicit start point — the refine stage of
/// two-stage calibration (design §6.3): polish the coarse winner with a
/// small step size, no restarts.
pub fn minimize_from(
    f: impl Fn(&[f64]) -> f64 + Sync,
    start: &[f64],
    cfg: &CalibConfig,
) -> OptimizeResult {
    let objective = |x: &DVector<f64>| f(x.as_slice());
    let mut state = CMAESOptions::new(start.to_vec(), cfg.sigma0)
        .max_function_evals(cfg.budget)
        .seed(cfg.seed)
        .build(objective)
        .expect("valid CMA-ES options");

    let result = state.run_parallel();
    let evals = state.function_evals();
    let best = result
        .overall_best
        .expect("at least one evaluation performed");
    OptimizeResult {
        best_x: best.point.as_slice().to_vec(),
        best_loss: best.value,
        evals,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refines_from_a_given_start_point() {
        // Two-stage support (design §6.3): the refine stage starts from
        // the coarse winner with a small step size and must not wander.
        let sphere = |x: &[f64]| x.iter().map(|v| (v - 0.3) * (v - 0.3)).sum::<f64>();
        let start = vec![0.35; 9]; // coarse result, slightly off the optimum
        let cfg = CalibConfig {
            budget: 800,
            sigma0: 0.08,
            seed: 7,
        };
        let result = minimize_from(sphere, &start, &cfg);
        assert!(
            result.best_loss < 1e-6,
            "refinement should polish to the optimum, got {}",
            result.best_loss
        );
    }

    #[test]
    fn same_seed_gives_identical_results() {
        // Reproducibility guard (design §6): candidate evaluation is pure
        // and sampling is seeded, so two runs with the same config must
        // agree bit-for-bit. Protects the parallel-evaluation path from
        // introducing evaluation-order dependence.
        let rosenbrock = |x: &[f64]| {
            x.windows(2)
                .map(|w| 100.0 * (w[1] - w[0] * w[0]).powi(2) + (1.0 - w[0]).powi(2))
                .sum::<f64>()
        };
        let cfg = CalibConfig {
            budget: 600,
            sigma0: 0.25,
            seed: 0xB100_5EED,
        };
        let a = minimize(rosenbrock, 6, &cfg);
        let b = minimize(rosenbrock, 6, &cfg);
        assert_eq!(a.best_loss.to_bits(), b.best_loss.to_bits());
        assert_eq!(a.best_x, b.best_x);
        assert_eq!(a.evals, b.evals);
    }

    #[test]
    fn converges_on_sphere_function() {
        // Smoke test (design C0.5): minimum at 0.3^9 inside the cube.
        let sphere = |x: &[f64]| x.iter().map(|v| (v - 0.3) * (v - 0.3)).sum::<f64>();
        let cfg = CalibConfig {
            budget: 3000,
            sigma0: 0.25,
            seed: 42,
        };
        let result = minimize(sphere, 9, &cfg);
        assert!(
            result.best_loss < 1e-6,
            "sphere should converge, got {}",
            result.best_loss
        );
        // Each restart may overshoot its share by up to one generation.
        assert!(result.evals <= 3200, "evals = {}", result.evals);
    }
}
