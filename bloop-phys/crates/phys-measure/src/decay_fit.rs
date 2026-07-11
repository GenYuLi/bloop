//! Decay envelope fitting: single- and dual-segment exponential decay models.
//!
//! Input is a log-amplitude envelope (time in seconds, level in dB). A pure
//! exponential decay in linear amplitude is a straight line in dB, so
//! single-segment fitting reduces to linear regression. Piano notes show
//! two-segment decay (prompt sound / aftersound, Weinreich 1977); dual-segment
//! fitting finds the knee via grid search, and BIC selects between models.
//!
//! Error contract: `Err` means the *input* is too degenerate to fit at all.
//! Pathological but fittable signals (constant or growing level) fit fine and
//! report their nature through `SingleFit::t60()` returning `f64::INFINITY`.
//!
//! Design: docs/plans/2026-07-11-realism-master-plan.md Phase M0.
//! Offline analysis — not hot path; heap allocation is fine.

use std::fmt;

/// Below this sum of squared time deviations the time axis carries no
/// information (all timestamps effectively identical). Envelope timestamps
/// are in seconds with ≥ millisecond spacing, so any real input is orders of
/// magnitude above this.
const DEGENERATE_SXX_SECS2: f64 = 1e-12;

/// Fitting failed because the input cannot support the model at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecayFitError {
    /// Fewer than 2 points: a line is not determined.
    NotEnoughPoints { got: usize },
    /// All timestamps are (effectively) identical.
    DegenerateTimeAxis,
}

impl fmt::Display for DecayFitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotEnoughPoints { got } => {
                write!(f, "decay fit needs at least 2 points, got {got}")
            }
            Self::DegenerateTimeAxis => {
                write!(f, "decay fit needs distinct timestamps")
            }
        }
    }
}

impl std::error::Error for DecayFitError {}

/// Result of fitting a single-segment (linear in dB) decay model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SingleFit {
    /// Fitted slope in dB per second (negative for a decaying signal).
    pub slope_db_per_s: f64,
    /// Fitted level at t = 0 in dB.
    pub intercept_db: f64,
    /// Residual sum of squares of the fit (dB²).
    pub rss: f64,
}

impl SingleFit {
    /// Time in seconds to decay by 60 dB.
    ///
    /// A non-decaying signal (slope ≥ 0, i.e. constant or growing) never
    /// reaches −60 dB, so the answer is `f64::INFINITY` — a total, sortable
    /// value, deliberately not an error: downstream calibration losses rank
    /// candidates, and `INFINITY` ranks last while `NaN` would poison the
    /// ranking. Callers that care *whether* the signal grew should inspect
    /// `slope_db_per_s` directly.
    pub fn t60(&self) -> f64 {
        if self.slope_db_per_s >= 0.0 {
            f64::INFINITY
        } else {
            60.0 / -self.slope_db_per_s
        }
    }
}

/// Fit a single-segment decay to `env`, a series of `(time_secs, level_db)`
/// points, by least-squares linear regression.
pub fn fit_single(env: &[(f64, f64)]) -> Result<SingleFit, DecayFitError> {
    let n = env.len();
    if n < 2 {
        return Err(DecayFitError::NotEnoughPoints { got: n });
    }

    let inv_n = 1.0 / n as f64;
    let t_mean = env.iter().map(|(t, _)| t).sum::<f64>() * inv_n;
    let y_mean = env.iter().map(|(_, y)| y).sum::<f64>() * inv_n;

    let mut sxx = 0.0;
    let mut sxy = 0.0;
    for &(t, y) in env {
        let dt = t - t_mean;
        sxx += dt * dt;
        sxy += dt * (y - y_mean);
    }
    if sxx < DEGENERATE_SXX_SECS2 {
        return Err(DecayFitError::DegenerateTimeAxis);
    }

    let slope = sxy / sxx;
    let intercept = y_mean - slope * t_mean;
    let rss = env
        .iter()
        .map(|&(t, y)| {
            let r = y - (intercept + slope * t);
            r * r
        })
        .sum();

    Ok(SingleFit {
        slope_db_per_s: slope,
        intercept_db: intercept,
        rss,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use approx::assert_relative_eq;

    /// Sampled straight line in dB domain: a pure exponential decay in
    /// linear amplitude is exactly linear in dB.
    fn line_env(slope_db_per_s: f64, intercept_db: f64, dur_secs: f64, dt: f64) -> Vec<(f64, f64)> {
        let n = (dur_secs / dt) as usize;
        (0..n)
            .map(|i| {
                let t = i as f64 * dt;
                (t, intercept_db + slope_db_per_s * t)
            })
            .collect()
    }

    #[test]
    fn recovers_t60_from_clean_decay() {
        // T60 = 2.0 s ⇔ slope = -30 dB/s. Spec: error < 5%.
        let env = line_env(-30.0, 0.0, 3.0, 0.01);
        let fit = fit_single(&env).unwrap();
        assert_relative_eq!(fit.t60(), 2.0, max_relative = 0.05);
        assert_relative_eq!(fit.slope_db_per_s, -30.0, max_relative = 1e-9);
        assert_relative_eq!(fit.intercept_db, 0.0, epsilon = 1e-9);
    }

    #[test]
    fn zero_slope_gives_infinite_t60() {
        let env = line_env(0.0, -10.0, 1.0, 0.01);
        let fit = fit_single(&env).unwrap();
        assert_eq!(fit.t60(), f64::INFINITY);
    }

    #[test]
    fn growing_signal_gives_infinite_t60() {
        // Positive slope (attack accidentally in the fit window): the signal
        // never decays 60 dB, so t60 is INFINITY, not a negative time.
        let env = line_env(5.0, -40.0, 1.0, 0.01);
        let fit = fit_single(&env).unwrap();
        assert_eq!(fit.t60(), f64::INFINITY);
    }

    #[test]
    fn fewer_than_two_points_is_error() {
        assert_eq!(
            fit_single(&[(0.0, -3.0)]),
            Err(DecayFitError::NotEnoughPoints { got: 1 })
        );
        assert_eq!(
            fit_single(&[]),
            Err(DecayFitError::NotEnoughPoints { got: 0 })
        );
    }

    #[test]
    fn identical_timestamps_is_error() {
        let env = [(1.0, -1.0), (1.0, -2.0), (1.0, -3.0)];
        assert_eq!(fit_single(&env), Err(DecayFitError::DegenerateTimeAxis));
    }
}
