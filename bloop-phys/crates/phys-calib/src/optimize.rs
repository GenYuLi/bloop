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

/// Minimize `f` over `dims` dimensions starting from the centre of the
/// normalized cube. Population size follows Hansen's default
/// λ = 4 + ⌊3·ln(n)⌋ (the `cmaes` crate applies it internally).
pub fn minimize(f: impl Fn(&[f64]) -> f64, dims: usize, cfg: &CalibConfig) -> OptimizeResult {
    let objective = |x: &DVector<f64>| f(x.as_slice());

    let mut state = CMAESOptions::new(vec![0.5; dims], cfg.sigma0)
        .max_function_evals(cfg.budget)
        .seed(cfg.seed)
        .build(objective)
        .expect("valid CMA-ES options");

    let result = state.run();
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
