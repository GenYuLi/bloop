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

/// Default knee search range (design doc §5.4): piano prompt/aftersound
/// transitions live well inside 0.1–4 s after onset.
const DEFAULT_KNEE_MIN_SECS: f64 = 0.1;
const DEFAULT_KNEE_MAX_SECS: f64 = 4.0;
/// 50 ms grid step: fine enough for the ±10% knee accuracy spec down to
/// knees of ~0.5 s, and 79 candidates keep the search cheap.
const DEFAULT_KNEE_STEP_SECS: f64 = 0.05;

/// A regression needs at least 2 points, so a knee candidate is only valid
/// if it leaves that many on both sides.
const MIN_POINTS_PER_SEGMENT: usize = 2;

/// Dual model is only physically meaningful if the two slopes differ by at
/// least this fraction of the prompt slope (design doc §5.4: below 20%,
/// fall back to single to avoid fitting noise as a fake knee).
const MIN_DUAL_SLOPE_DIFF_RATIO: f64 = 0.2;

/// Floor for RSS inside BIC's logarithm: keeps perfectly-fitting synthetic
/// data (RSS = 0) from producing ln(0) = -inf and breaking the comparison.
const RSS_FLOOR_DB2: f64 = 1e-12;

/// Free parameters per model for BIC: single = slope + intercept; dual adds
/// a second slope/intercept pair and the knee position.
const SINGLE_PARAM_COUNT: f64 = 2.0;
const DUAL_PARAM_COUNT: f64 = 5.0;

/// Samples within this margin above the noise floor are dominated by it
/// rather than by the decaying signal (design doc §5.4: floor + 6 dB).
pub(crate) const NOISE_FLOOR_MARGIN_DB: f64 = 6.0;

/// Fitting failed because the input cannot support the model at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecayFitError {
    /// Fewer than 2 points: a line is not determined.
    NotEnoughPoints { got: usize },
    /// All timestamps are (effectively) identical.
    DegenerateTimeAxis,
    /// No knee candidate in the grid leaves enough points on both sides.
    NoValidKnee,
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
            Self::NoValidKnee => {
                write!(
                    f,
                    "no knee candidate splits the envelope into two fittable segments"
                )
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

/// Knee candidate grid for dual-segment fitting: `min_secs` to `max_secs`
/// inclusive, in `step_secs` increments.
#[derive(Debug, Clone, Copy)]
pub struct KneeGrid {
    pub min_secs: f64,
    pub max_secs: f64,
    pub step_secs: f64,
}

impl Default for KneeGrid {
    fn default() -> Self {
        Self {
            min_secs: DEFAULT_KNEE_MIN_SECS,
            max_secs: DEFAULT_KNEE_MAX_SECS,
            step_secs: DEFAULT_KNEE_STEP_SECS,
        }
    }
}

/// Result of fitting a dual-segment decay model (prompt sound + aftersound).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DualFit {
    /// Knee position in seconds; points with `t <= knee` belong to the
    /// prompt segment.
    pub knee_secs: f64,
    /// Fit of the segment before the knee (fast decay).
    pub prompt: SingleFit,
    /// Fit of the segment after the knee (slow decay).
    pub after: SingleFit,
    /// Combined residual sum of squares of both segments (dB²).
    pub rss: f64,
}

/// Fit a dual-segment decay by grid search over knee candidates, fitting
/// each side independently and keeping the split with the smallest total
/// residual. `env` must be time-ordered (envelopes are by construction).
pub fn fit_dual(env: &[(f64, f64)], grid: &KneeGrid) -> Result<DualFit, DecayFitError> {
    debug_assert!(
        env.windows(2).all(|w| w[0].0 <= w[1].0),
        "envelope must be time-ordered"
    );

    let num_steps = ((grid.max_secs - grid.min_secs) / grid.step_secs).round() as usize;
    let mut best: Option<DualFit> = None;
    for i in 0..=num_steps {
        let knee = grid.min_secs + i as f64 * grid.step_secs;
        let split = env.partition_point(|&(t, _)| t <= knee);
        if split < MIN_POINTS_PER_SEGMENT || env.len() - split < MIN_POINTS_PER_SEGMENT {
            continue;
        }
        let (Ok(prompt), Ok(after)) = (fit_single(&env[..split]), fit_single(&env[split..])) else {
            continue;
        };
        let rss = prompt.rss + after.rss;
        if best.is_none_or(|b| rss < b.rss) {
            best = Some(DualFit {
                knee_secs: knee,
                prompt,
                after,
                rss,
            });
        }
    }
    best.ok_or(DecayFitError::NoValidKnee)
}

/// Model chosen by `fit_decay`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DecayFit {
    Single(SingleFit),
    Dual(DualFit),
}

/// Temperature of the soft model-selection sigmoid, in per-point log-RSS
/// units: the weight ramps over roughly ±2T of evidence per sample.
const SOFT_BIC_TEMPERATURE: f64 = 0.5;

/// Measurement-noise prior (dB std) added to both models' RSS before
/// comparing: near-perfect fits otherwise produce explosive RSS ratios
/// (1e-6 vs 1e-9 reads as 1000× evidence for a physically meaningless
/// absolute difference). No fit can claim more precision than this.
const SOFT_NOISE_PRIOR_DB: f64 = 0.1;

/// T60 bound used inside blends: keeps ln() finite for non-decaying fits.
const SOFT_T60_CLAMP_SECS: f64 = 1e4;

/// Soft-selected decay model: both fits plus a continuous weight, so
/// downstream losses stay continuous where the hard Single/Dual switch
/// would jump (the glassy-landscape fix, C1 lab notes 2026-07-11).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoftDecayFit {
    pub single: SingleFit,
    /// Best dual fit, if any knee candidate was fittable at all.
    pub dual: Option<DualFit>,
    /// How much the evidence favours the dual model, in [0, 1]:
    /// sigmoid of per-point BIC advantage × smoothstep of the slope
    /// difference (a "dual" fit with equal slopes is not a knee).
    pub dual_weight: f64,
}

impl SoftDecayFit {
    /// Prompt T60 blended geometrically between the two models (T60 is
    /// ratio-scale, so the blend happens in log space).
    pub fn t60_prompt(&self) -> f64 {
        let single_t60 = self.single.t60().min(SOFT_T60_CLAMP_SECS);
        match &self.dual {
            Some(d) if self.dual_weight > 0.0 => {
                let dual_t60 = d.prompt.t60().min(SOFT_T60_CLAMP_SECS);
                (single_t60.ln() * (1.0 - self.dual_weight) + dual_t60.ln() * self.dual_weight)
                    .exp()
            }
            _ => single_t60,
        }
    }

    /// Aftersound T60 of the dual fit; meaningful in proportion to
    /// `dual_weight` (callers weight it accordingly).
    pub fn t60_after(&self) -> Option<f64> {
        self.dual
            .as_ref()
            .map(|d| d.after.t60().min(SOFT_T60_CLAMP_SECS))
    }

    /// Knee position of the dual fit; same weighting caveat as `t60_after`.
    pub fn knee_secs(&self) -> Option<f64> {
        self.dual.as_ref().map(|d| d.knee_secs)
    }
}

/// Fit both models and return them with a CONTINUOUS selection weight
/// instead of a hard choice — see `SoftDecayFit`.
pub fn fit_decay_soft(env: &[(f64, f64)]) -> Result<SoftDecayFit, DecayFitError> {
    let single = fit_single(env)?;
    let dual = match fit_dual(env, &KneeGrid::default()) {
        Ok(d) => Some(d),
        Err(DecayFitError::NoValidKnee) => None,
        Err(e) => return Err(e),
    };

    let dual_weight = dual.as_ref().map_or(0.0, |d| {
        let n = env.len() as f64;
        // Per-point BIC advantage of the dual model (positive = dual wins):
        // ln(RSS_s/n) − ln(RSS_d/n) − Δk·ln(n)/n, all per sample so the
        // temperature is independent of envelope length.
        let prior = n * SOFT_NOISE_PRIOR_DB * SOFT_NOISE_PRIOR_DB;
        let delta = ((single.rss + prior) / n).ln()
            - ((d.rss + prior) / n).ln()
            - (DUAL_PARAM_COUNT - SINGLE_PARAM_COUNT) * n.ln() / n;
        let bic_w = 1.0 / (1.0 + (-delta / SOFT_BIC_TEMPERATURE).exp());

        // Slope-similarity gate, smooth version of the 20% rule: equal
        // slopes mean the "knee" is fiction no matter what BIC says.
        let ratio = (d.prompt.slope_db_per_s - d.after.slope_db_per_s).abs()
            / d.prompt.slope_db_per_s.abs().max(1e-12);
        let r = (ratio / MIN_DUAL_SLOPE_DIFF_RATIO).clamp(0.0, 1.0);
        let ratio_w = r * r * (3.0 - 2.0 * r);

        bic_w * ratio_w
    });

    Ok(SoftDecayFit {
        single,
        dual,
        dual_weight,
    })
}

/// Fit both models and select between them.
///
/// Dual wins only if (a) its slopes differ enough to be a physically
/// meaningful prompt/aftersound pair, and (b) BIC prefers it — the residual
/// improvement outweighs the 3 extra parameters. BIC under Gaussian
/// residuals: `n·ln(RSS/n) + k·ln(n)`, lower is better.
pub fn fit_decay(env: &[(f64, f64)]) -> Result<DecayFit, DecayFitError> {
    let single = fit_single(env)?;
    let dual = match fit_dual(env, &KneeGrid::default()) {
        Ok(d) => d,
        Err(DecayFitError::NoValidKnee) => return Ok(DecayFit::Single(single)),
        Err(e) => return Err(e),
    };

    let slope_diff = (dual.prompt.slope_db_per_s - dual.after.slope_db_per_s).abs();
    if slope_diff < MIN_DUAL_SLOPE_DIFF_RATIO * dual.prompt.slope_db_per_s.abs() {
        return Ok(DecayFit::Single(single));
    }

    let n = env.len() as f64;
    let bic = |rss: f64, k: f64| n * (rss.max(RSS_FLOOR_DB2) / n).ln() + k * n.ln();
    if bic(dual.rss, DUAL_PARAM_COUNT) < bic(single.rss, SINGLE_PARAM_COUNT) {
        Ok(DecayFit::Dual(dual))
    } else {
        Ok(DecayFit::Single(single))
    }
}

/// Like `fit_decay`, but first discards samples at or below
/// `noise_floor_db` + 6 dB, where the measured envelope tracks the noise
/// floor instead of the decay. Without this, the flattened tail drags T60
/// long or gets fit as a fake aftersound.
pub fn fit_decay_with_floor(
    env: &[(f64, f64)],
    noise_floor_db: f64,
) -> Result<DecayFit, DecayFitError> {
    let kept: Vec<(f64, f64)> = env
        .iter()
        .copied()
        .filter(|&(_, y)| y > noise_floor_db + NOISE_FLOOR_MARGIN_DB)
        .collect();
    fit_decay(&kept)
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

    /// Two-segment envelope, continuous at the knee (prompt sound then
    /// aftersound, Weinreich 1977).
    fn dual_env(
        slope_prompt: f64,
        slope_after: f64,
        knee_secs: f64,
        dur_secs: f64,
        dt: f64,
    ) -> Vec<(f64, f64)> {
        let level_at_knee = slope_prompt * knee_secs;
        let n = (dur_secs / dt) as usize;
        (0..n)
            .map(|i| {
                let t = i as f64 * dt;
                let db = if t <= knee_secs {
                    slope_prompt * t
                } else {
                    level_at_knee + slope_after * (t - knee_secs)
                };
                (t, db)
            })
            .collect()
    }

    #[test]
    fn recovers_dual_decay_knee_and_slopes() {
        // Spec: -20/-6 dB/s, knee = 0.8 s → knee ±10%, both T60 within 10%.
        let env = dual_env(-20.0, -6.0, 0.8, 3.0, 0.01);
        let fit = fit_dual(&env, &KneeGrid::default()).unwrap();
        assert_relative_eq!(fit.knee_secs, 0.8, max_relative = 0.10);
        assert_relative_eq!(fit.prompt.t60(), 60.0 / 20.0, max_relative = 0.10);
        assert_relative_eq!(fit.after.t60(), 60.0 / 6.0, max_relative = 0.10);
    }

    #[test]
    fn dual_fit_beats_single_on_two_segment_data() {
        let env = dual_env(-20.0, -6.0, 0.8, 3.0, 0.01);
        let single = fit_single(&env).unwrap();
        let dual = fit_dual(&env, &KneeGrid::default()).unwrap();
        assert!(dual.rss < single.rss);
    }

    /// Deterministic uniform noise in ±amp_db, via a fixed-seed LCG — no
    /// rand dependency, reproducible across runs (calibration determinism
    /// rule applies to tests too).
    fn add_noise_db(env: &mut [(f64, f64)], amp_db: f64) {
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        for (_, y) in env.iter_mut() {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let unit = (state >> 11) as f64 / (1u64 << 53) as f64;
            *y += (unit - 0.5) * 2.0 * amp_db;
        }
    }

    #[test]
    fn selects_dual_model_on_two_segment_data() {
        let env = dual_env(-20.0, -6.0, 0.8, 3.0, 0.01);
        match fit_decay(&env).unwrap() {
            DecayFit::Dual(d) => assert_relative_eq!(d.knee_secs, 0.8, max_relative = 0.10),
            other => panic!("expected Dual, got {other:?}"),
        }
    }

    #[test]
    fn noisy_single_segment_rejects_false_knee() {
        // Spec: single decay + noise ⇒ report Single. ±0.1 dB envelope
        // jitter ≈ 1% amplitude jitter ≈ 40 dB SNR. Dual's extra freedom
        // always shaves some residual; BIC's complexity penalty must win.
        let mut env = line_env(-30.0, 0.0, 3.0, 0.01);
        add_noise_db(&mut env, 0.1);
        match fit_decay(&env).unwrap() {
            DecayFit::Single(s) => assert_relative_eq!(s.t60(), 2.0, max_relative = 0.05),
            other => panic!("expected Single, got {other:?}"),
        }
    }

    #[test]
    fn near_identical_slopes_fall_back_to_single() {
        // A real but tiny bend (-20 vs -18 dB/s = 10% difference) is below
        // the 20% threshold: physically uninteresting as a prompt/aftersound
        // pair, so it must not be reported as one even though a dual fit
        // has lower residual.
        let env = dual_env(-20.0, -18.0, 0.8, 3.0, 0.01);
        assert!(matches!(fit_decay(&env).unwrap(), DecayFit::Single(_)));
    }

    #[test]
    fn knee_grid_outside_data_is_error() {
        // Envelope much shorter than the smallest knee candidate: no split
        // leaves 2 points on both sides, so there is nothing to fit.
        let env = line_env(-30.0, 0.0, 0.05, 0.01);
        assert_eq!(
            fit_dual(&env, &KneeGrid::default()),
            Err(DecayFitError::NoValidKnee)
        );
    }

    /// T60 = 2.0 s decay from 0 dB, recorded over a -40 dB noise floor: the
    /// measured envelope flattens once the signal sinks into the floor.
    fn floored_env() -> Vec<(f64, f64)> {
        line_env(-30.0, 0.0, 3.0, 0.01)
            .into_iter()
            .map(|(t, y)| (t, y.max(-40.0)))
            .collect()
    }

    #[test]
    fn unguarded_fit_sees_noise_floor_as_aftersound() {
        // Documents the failure mode M0.4 exists for: the flat tail looks
        // exactly like a slow aftersound, so the model selector picks Dual.
        assert!(matches!(
            fit_decay(&floored_env()).unwrap(),
            DecayFit::Dual(_)
        ));
    }

    #[test]
    fn floor_guard_recovers_t60_despite_noise_floor() {
        // Spec: with the floor excluded (floor + 6 dB margin), the true
        // single-segment decay is recovered within 5%.
        match fit_decay_with_floor(&floored_env(), -40.0).unwrap() {
            DecayFit::Single(s) => assert_relative_eq!(s.t60(), 2.0, max_relative = 0.05),
            other => panic!("expected Single, got {other:?}"),
        }
    }

    #[test]
    fn envelope_entirely_below_floor_is_error() {
        let env = line_env(-30.0, -50.0, 1.0, 0.01);
        assert_eq!(
            fit_decay_with_floor(&env, -40.0),
            Err(DecayFitError::NotEnoughPoints { got: 0 })
        );
    }

    /// Two-segment envelope whose second slope interpolates between "same
    /// as prompt" (no knee) and "much slower" (clear knee).
    fn bendable_env(after_slope: f64) -> Vec<(f64, f64)> {
        let mut env = dual_env(-20.0, after_slope, 0.8, 3.0, 0.01);
        add_noise_db(&mut env, 0.05);
        env
    }

    #[test]
    fn soft_dual_weight_is_continuous_in_knee_depth() {
        // The hard Single/Dual switch makes any loss built on knee features
        // discontinuous in the physical parameters — CMA-ES then sees a
        // glassy landscape (C1 runs 4/6). The soft weight must instead ramp
        // smoothly from ~0 (no knee) to ~1 (clear knee), with no jump
        // larger than 0.35 between neighbouring slope steps.
        let slopes: Vec<f64> = (0..=20).map(|i| -20.0 + i as f64 * 0.7).collect();
        let weights: Vec<f64> = slopes
            .iter()
            .map(|&s| fit_decay_soft(&bendable_env(s)).unwrap().dual_weight)
            .collect();

        let flat = fit_decay_soft(&bendable_env(-20.0)).unwrap();
        let kneed = fit_decay_soft(&bendable_env(-5.0)).unwrap();
        assert!(
            flat.dual_weight < 0.2,
            "no knee → weight ~0, got {}",
            flat.dual_weight
        );
        assert!(
            kneed.dual_weight > 0.8,
            "clear knee → weight ~1, got {}",
            kneed.dual_weight
        );

        for w in weights.windows(2) {
            assert!(
                (w[1] - w[0]).abs() < 0.35,
                "weight must ramp, not jump: {} → {}",
                w[0],
                w[1]
            );
        }
    }

    #[test]
    fn soft_fit_blends_prompt_t60_between_models() {
        // At near-zero dual weight the blended prompt T60 must match the
        // single fit; at high weight, the dual prompt fit.
        let flat = fit_decay_soft(&bendable_env(-20.0)).unwrap();
        assert!(
            (flat.t60_prompt() - flat.single.t60()).abs() / flat.single.t60() < 0.05,
            "flat envelope: blended {} vs single {}",
            flat.t60_prompt(),
            flat.single.t60()
        );

        let kneed = fit_decay_soft(&bendable_env(-5.0)).unwrap();
        let dual = kneed.dual.as_ref().expect("clear knee has a dual fit");
        assert!(
            (kneed.t60_prompt() - dual.prompt.t60()).abs() / dual.prompt.t60() < 0.05,
            "kneed envelope: blended {} vs dual prompt {}",
            kneed.t60_prompt(),
            dual.prompt.t60()
        );
    }
}
