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
pub fn minimize(f: impl Fn(&[f64]) -> f64, dims: usize, cfg: &CalibConfig) -> OptimizeResult {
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

        let result = state.run();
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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(result.evals <= 3000);
    }
}
