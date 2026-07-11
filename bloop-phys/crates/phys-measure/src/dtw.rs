//! Dynamic Time Warping (DTW) for temporal alignment.
//!
//! Aligns two signals before spectral comparison to handle
//! timing differences (attack onset, decay rate).
//!
//! Three main entry points:
//! - [`dtw_distance`]: O(n*m) DTW distance only (no path).
//! - [`dtw_align`]: O(n*m) DTW with full warping path backtrack.
//! - [`fast_dtw`]: FastDTW approximation using recursive coarsening
//!   + Sakoe-Chiba band constraint. O(n * radius) typical.
//!
//! Cost function: squared Euclidean distance `|a[i] - b[j]|²`.

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Minimum radius for FastDTW Sakoe-Chiba band. Below this we fall back
/// to exact DTW since the band is too narrow to be useful.
const FAST_DTW_MIN_SIZE: usize = 16;

/// Default coarsening factor for FastDTW (halve each level).
const COARSEN_FACTOR: usize = 2;

// ---------------------------------------------------------------------------
// Public types
// ---------------------------------------------------------------------------

/// Result of a full DTW alignment.
#[derive(Debug, Clone)]
pub struct DtwResult {
    /// Accumulated DTW distance (sum of squared Euclidean element costs
    /// along the optimal path).
    pub distance: f64,

    /// Optimal warping path from `(0, 0)` to `(n-1, m-1)`.
    /// Each entry `(i, j)` maps index `i` in `seq_a` to index `j` in `seq_b`.
    /// The path is monotonically non-decreasing in both coordinates and
    /// each step increments at least one coordinate by 1.
    pub path: Vec<(usize, usize)>,
}

// ---------------------------------------------------------------------------
// Core DTW — O(n*m)
// ---------------------------------------------------------------------------

/// Compute the DTW distance between two sequences (no warping path).
///
/// Returns the accumulated minimum-cost alignment distance using
/// squared Euclidean element cost: `|a[i] - b[j]|²`.
///
/// # Panics
///
/// Panics if either input is empty.
pub fn dtw_distance(seq_a: &[f64], seq_b: &[f64]) -> f64 {
    assert!(
        !seq_a.is_empty() && !seq_b.is_empty(),
        "DTW inputs must be non-empty"
    );

    let n = seq_a.len();
    let m = seq_b.len();

    // Two-row DP to save memory: we only need the previous row.
    let mut prev = vec![f64::INFINITY; m];
    let mut curr = vec![f64::INFINITY; m];

    // Base case: (0, 0)
    prev[0] = sq_dist(seq_a[0], seq_b[0]);

    // Fill first row: can only come from the left.
    for j in 1..m {
        prev[j] = prev[j - 1] + sq_dist(seq_a[0], seq_b[j]);
    }

    for i in 1..n {
        // First column: can only come from above.
        curr[0] = prev[0] + sq_dist(seq_a[i], seq_b[0]);

        for j in 1..m {
            let cost = sq_dist(seq_a[i], seq_b[j]);
            curr[j] = cost + min3(prev[j], curr[j - 1], prev[j - 1]);
        }

        std::mem::swap(&mut prev, &mut curr);
        // Reset curr to infinity for next iteration.
        for v in curr.iter_mut() {
            *v = f64::INFINITY;
        }
    }

    // After the last swap, result is in `prev[m-1]`.
    prev[m - 1]
}

/// Compute DTW distance and the optimal warping path via backtracking.
///
/// Uses the full O(n*m) cost matrix so the path can be recovered.
///
/// # Panics
///
/// Panics if either input is empty.
pub fn dtw_align(seq_a: &[f64], seq_b: &[f64]) -> DtwResult {
    assert!(
        !seq_a.is_empty() && !seq_b.is_empty(),
        "DTW inputs must be non-empty"
    );

    let n = seq_a.len();
    let m = seq_b.len();

    // Full cost matrix for backtracking.
    let mut cost = vec![f64::INFINITY; n * m];

    // Helper to index into the flat matrix.
    let idx = |i: usize, j: usize| -> usize { i * m + j };

    // Base case.
    cost[idx(0, 0)] = sq_dist(seq_a[0], seq_b[0]);

    // First row.
    for j in 1..m {
        cost[idx(0, j)] = cost[idx(0, j - 1)] + sq_dist(seq_a[0], seq_b[j]);
    }

    // First column.
    for i in 1..n {
        cost[idx(i, 0)] = cost[idx(i - 1, 0)] + sq_dist(seq_a[i], seq_b[0]);
    }

    // Fill the rest.
    for i in 1..n {
        for j in 1..m {
            let c = sq_dist(seq_a[i], seq_b[j]);
            cost[idx(i, j)] = c + min3(
                cost[idx(i - 1, j)],
                cost[idx(i, j - 1)],
                cost[idx(i - 1, j - 1)],
            );
        }
    }

    let distance = cost[idx(n - 1, m - 1)];
    let path = backtrack(&cost, n, m);

    DtwResult { distance, path }
}

// ---------------------------------------------------------------------------
// FastDTW — approximate DTW with Sakoe-Chiba band
// ---------------------------------------------------------------------------

/// FastDTW approximation (Salvador & Chan, 2007).
///
/// Recursively coarsens both sequences by factor 2, solves DTW on the
/// coarsened version, projects the warping path back, and expands it
/// by `radius` to form a Sakoe-Chiba band constraint for the finer
/// resolution. This yields O(n * radius) time complexity.
///
/// # Arguments
///
/// * `seq_a`, `seq_b` — input sequences
/// * `radius` — half-width of the Sakoe-Chiba band around the projected path
///
/// # Panics
///
/// Panics if either input is empty.
pub fn fast_dtw(seq_a: &[f64], seq_b: &[f64], radius: usize) -> f64 {
    assert!(
        !seq_a.is_empty() && !seq_b.is_empty(),
        "DTW inputs must be non-empty"
    );

    let n = seq_a.len();
    let m = seq_b.len();

    // For small inputs, exact DTW is fast enough.
    if n <= FAST_DTW_MIN_SIZE || m <= FAST_DTW_MIN_SIZE {
        return dtw_distance(seq_a, seq_b);
    }

    // 1. Coarsen both sequences by averaging pairs.
    let coarse_a = coarsen(seq_a);
    let coarse_b = coarsen(seq_b);

    // 2. Recursively solve on coarsened sequences.
    let coarse_result = fast_dtw_with_path(&coarse_a, &coarse_b, radius);

    // 3. Project coarse path back to original resolution and expand by radius.
    let band = project_and_expand(&coarse_result.path, n, m, radius);

    // 4. Solve DTW constrained to the band.
    dtw_banded(seq_a, seq_b, &band)
}

/// Resample `signal` according to a DTW warping path so that it aligns
/// with a target of length `target_len`.
///
/// For each output index `t` in `0..target_len`, we find all path entries
/// whose second coordinate equals `t` and average the corresponding
/// `signal` values (indexed by the first coordinate). If no path entry
/// maps to a given output index, the previous value is held.
///
/// # Arguments
///
/// * `signal` — the source signal (length should match the first axis of `path`)
/// * `path` — warping path `(i, j)` from DTW alignment
/// * `target_len` — desired output length (should match the second axis of `path`)
pub fn apply_warp(signal: &[f64], path: &[(usize, usize)], target_len: usize) -> Vec<f64> {
    if target_len == 0 || path.is_empty() || signal.is_empty() {
        return vec![0.0; target_len];
    }

    let mut output = vec![0.0; target_len];
    let mut counts = vec![0u32; target_len];

    for &(i, j) in path {
        if j < target_len && i < signal.len() {
            output[j] += signal[i];
            counts[j] += 1;
        }
    }

    // Average where we have multiple mappings.
    for t in 0..target_len {
        if counts[t] > 0 {
            output[t] /= counts[t] as f64;
        }
    }

    // Fill gaps (indices with no mapping) by holding the previous value.
    let mut last = 0.0;
    for t in 0..target_len {
        if counts[t] == 0 {
            output[t] = last;
        } else {
            last = output[t];
        }
    }

    output
}

// ---------------------------------------------------------------------------
// Private helpers
// ---------------------------------------------------------------------------

/// Squared Euclidean distance between two scalars.
#[inline]
fn sq_dist(a: f64, b: f64) -> f64 {
    let d = a - b;
    d * d
}

/// Minimum of three f64 values.
#[inline]
fn min3(a: f64, b: f64, c: f64) -> f64 {
    a.min(b).min(c)
}

/// Backtrack through the full cost matrix to recover the optimal warping path.
///
/// Returns the path from `(0, 0)` to `(n-1, m-1)`.
fn backtrack(cost: &[f64], n: usize, m: usize) -> Vec<(usize, usize)> {
    let idx = |i: usize, j: usize| -> usize { i * m + j };

    let mut path = Vec::with_capacity(n + m);
    let mut i = n - 1;
    let mut j = m - 1;
    path.push((i, j));

    while i > 0 || j > 0 {
        if i == 0 {
            j -= 1;
        } else if j == 0 {
            i -= 1;
        } else {
            // Choose the predecessor with minimum cost.
            let diag = cost[idx(i - 1, j - 1)];
            let up = cost[idx(i - 1, j)];
            let left = cost[idx(i, j - 1)];

            if diag <= up && diag <= left {
                i -= 1;
                j -= 1;
            } else if up <= left {
                i -= 1;
            } else {
                j -= 1;
            }
        }
        path.push((i, j));
    }

    path.reverse();
    path
}

/// Coarsen a sequence by averaging consecutive pairs.
/// If the length is odd, the last element is kept as-is.
fn coarsen(seq: &[f64]) -> Vec<f64> {
    let n = seq.len();
    let out_len = (n + 1) / 2;
    let mut out = Vec::with_capacity(out_len);

    let mut i = 0;
    while i + 1 < n {
        out.push((seq[i] + seq[i + 1]) * 0.5);
        i += 2;
    }
    if i < n {
        out.push(seq[i]);
    }

    out
}

/// Recursive helper for FastDTW that returns both distance and path.
fn fast_dtw_with_path(seq_a: &[f64], seq_b: &[f64], radius: usize) -> DtwResult {
    let n = seq_a.len();
    let m = seq_b.len();

    if n <= FAST_DTW_MIN_SIZE || m <= FAST_DTW_MIN_SIZE {
        return dtw_align(seq_a, seq_b);
    }

    let coarse_a = coarsen(seq_a);
    let coarse_b = coarsen(seq_b);

    let coarse_result = fast_dtw_with_path(&coarse_a, &coarse_b, radius);
    let band = project_and_expand(&coarse_result.path, n, m, radius);

    dtw_banded_with_path(seq_a, seq_b, &band)
}

/// Project a coarse-level warping path to finer resolution and expand
/// each cell by `radius` to produce a set of allowed `(i, j)` cells
/// (Sakoe-Chiba band).
///
/// Returns a sorted, deduplicated list of allowed cells.
fn project_and_expand(
    coarse_path: &[(usize, usize)],
    n: usize,
    m: usize,
    radius: usize,
) -> Vec<(usize, usize)> {
    // Use a boolean grid to collect allowed cells efficiently.
    // For very large inputs this could be replaced with a sorted set,
    // but for audio comparison lengths this is fine.
    let mut allowed = vec![false; n * m];
    let idx = |i: usize, j: usize| -> usize { i * m + j };

    for &(ci, cj) in coarse_path {
        // Each coarse cell (ci, cj) maps to fine cells (2*ci, 2*cj),
        // (2*ci+1, 2*cj), (2*ci, 2*cj+1), (2*ci+1, 2*cj+1).
        let fi_base = ci * COARSEN_FACTOR;
        let fj_base = cj * COARSEN_FACTOR;

        for fi in fi_base..=(fi_base + 1).min(n - 1) {
            for fj in fj_base..=(fj_base + 1).min(m - 1) {
                // Expand by radius.
                let i_lo = fi.saturating_sub(radius);
                let i_hi = (fi + radius).min(n - 1);
                let j_lo = fj.saturating_sub(radius);
                let j_hi = (fj + radius).min(m - 1);

                for i in i_lo..=i_hi {
                    for j in j_lo..=j_hi {
                        allowed[idx(i, j)] = true;
                    }
                }
            }
        }
    }

    // Ensure start and end cells are always in the band.
    allowed[idx(0, 0)] = true;
    if n > 0 && m > 0 {
        allowed[idx(n - 1, m - 1)] = true;
    }

    // Collect sorted cells (row-major order is already sorted by (i, j)).
    let mut cells = Vec::new();
    for i in 0..n {
        for j in 0..m {
            if allowed[idx(i, j)] {
                cells.push((i, j));
            }
        }
    }

    cells
}

/// DTW constrained to allowed cells (Sakoe-Chiba band), distance only.
fn dtw_banded(seq_a: &[f64], seq_b: &[f64], band: &[(usize, usize)]) -> f64 {
    let result = dtw_banded_with_path(seq_a, seq_b, band);
    result.distance
}

/// DTW constrained to allowed cells with full path recovery.
fn dtw_banded_with_path(seq_a: &[f64], seq_b: &[f64], band: &[(usize, usize)]) -> DtwResult {
    use std::collections::HashMap;

    let n = seq_a.len();
    let m = seq_b.len();

    // Map allowed cells to their accumulated cost.
    let mut cost: HashMap<(usize, usize), f64> = HashMap::with_capacity(band.len());

    // Initialize all band cells to infinity.
    for &(i, j) in band {
        cost.insert((i, j), f64::INFINITY);
    }

    // Fill DP within the band.
    for &(i, j) in band {
        let c = sq_dist(seq_a[i], seq_b[j]);

        if i == 0 && j == 0 {
            cost.insert((0, 0), c);
            continue;
        }

        let mut best = f64::INFINITY;

        if i > 0 {
            if let Some(&v) = cost.get(&(i - 1, j)) {
                best = best.min(v);
            }
        }
        if j > 0 {
            if let Some(&v) = cost.get(&(i, j - 1)) {
                best = best.min(v);
            }
        }
        if i > 0 && j > 0 {
            if let Some(&v) = cost.get(&(i - 1, j - 1)) {
                best = best.min(v);
            }
        }

        if best.is_finite() {
            cost.insert((i, j), c + best);
        }
        // If no predecessor is reachable, leave as INFINITY.
    }

    let distance = cost.get(&(n - 1, m - 1)).copied().unwrap_or(f64::INFINITY);

    // Backtrack through banded cost to recover path.
    let mut path = Vec::with_capacity(n + m);
    let mut i = n - 1;
    let mut j = m - 1;
    path.push((i, j));

    while i > 0 || j > 0 {
        if i == 0 {
            j -= 1;
        } else if j == 0 {
            i -= 1;
        } else {
            let diag = cost.get(&(i - 1, j - 1)).copied().unwrap_or(f64::INFINITY);
            let up = cost.get(&(i - 1, j)).copied().unwrap_or(f64::INFINITY);
            let left = cost.get(&(i, j - 1)).copied().unwrap_or(f64::INFINITY);

            if diag <= up && diag <= left {
                i -= 1;
                j -= 1;
            } else if up <= left {
                i -= 1;
            } else {
                j -= 1;
            }
        }
        path.push((i, j));
    }

    path.reverse();

    DtwResult { distance, path }
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// Tolerance for floating-point comparisons.
    const EPS: f64 = 1e-10;

    // -----------------------------------------------------------------------
    // dtw_distance
    // -----------------------------------------------------------------------

    #[test]
    fn identical_sequences_distance_zero() {
        let seq = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let dist = dtw_distance(&seq, &seq);
        assert!(dist.abs() < EPS, "Expected 0.0, got {dist}");
    }

    #[test]
    fn single_element_sequences() {
        let dist = dtw_distance(&[3.0], &[5.0]);
        let expected = 4.0; // (3 - 5)^2
        assert!(
            (dist - expected).abs() < EPS,
            "Expected {expected}, got {dist}"
        );
    }

    #[test]
    fn different_length_sequences() {
        // DTW should handle sequences of different lengths.
        let a = vec![1.0, 2.0, 3.0];
        let b = vec![1.0, 2.0, 3.0, 3.0, 3.0];
        let dist = dtw_distance(&a, &b);
        // Optimal alignment: (0,0),(1,1),(2,2),(2,3),(2,4) → all zero cost.
        assert!(dist.abs() < EPS, "Expected ~0.0, got {dist}");
    }

    // -----------------------------------------------------------------------
    // dtw_align — path properties
    // -----------------------------------------------------------------------

    #[test]
    fn align_identical_sequences() {
        let seq = vec![0.0, 1.0, 2.0, 3.0];
        let result = dtw_align(&seq, &seq);
        assert!(result.distance.abs() < EPS);

        // Path should be the diagonal.
        assert_eq!(result.path.len(), seq.len());
        for (k, &(i, j)) in result.path.iter().enumerate() {
            assert_eq!(i, k);
            assert_eq!(j, k);
        }
    }

    #[test]
    fn path_starts_at_origin() {
        let a = vec![1.0, 3.0, 5.0, 7.0];
        let b = vec![2.0, 4.0, 6.0];
        let result = dtw_align(&a, &b);
        assert_eq!(result.path.first(), Some(&(0, 0)));
    }

    #[test]
    fn path_ends_at_corner() {
        let a = vec![1.0, 3.0, 5.0, 7.0];
        let b = vec![2.0, 4.0, 6.0];
        let result = dtw_align(&a, &b);
        assert_eq!(result.path.last(), Some(&(a.len() - 1, b.len() - 1)));
    }

    #[test]
    fn path_monotonicity() {
        let a = vec![0.0, 1.0, 0.0, 1.0, 0.0];
        let b = vec![0.0, 0.5, 1.0, 0.5, 0.0, 0.5, 1.0];
        let result = dtw_align(&a, &b);

        for k in 1..result.path.len() {
            let (pi, pj) = result.path[k - 1];
            let (ci, cj) = result.path[k];

            // Monotonically non-decreasing.
            assert!(ci >= pi, "i decreased at step {k}: {pi} -> {ci}");
            assert!(cj >= pj, "j decreased at step {k}: {pj} -> {cj}");

            // Each step moves at least one coordinate.
            let di = ci - pi;
            let dj = cj - pj;
            assert!(
                di + dj >= 1,
                "No progress at step {k}: ({pi},{pj}) -> ({ci},{cj})"
            );

            // Each step moves at most 1 in each coordinate.
            assert!(di <= 1, "i jumped more than 1 at step {k}");
            assert!(dj <= 1, "j jumped more than 1 at step {k}");
        }
    }

    // -----------------------------------------------------------------------
    // Time-shifted sine waves
    // -----------------------------------------------------------------------

    #[test]
    fn time_shifted_sine_small_distance() {
        let n = 200;
        let freq = 5.0; // cycles per sequence length
        let shift = 10; // samples of shift

        let sine_a: Vec<f64> = (0..n)
            .map(|i| (2.0 * std::f64::consts::PI * freq * i as f64 / n as f64).sin())
            .collect();

        let sine_b: Vec<f64> = (0..n)
            .map(|i| {
                (2.0 * std::f64::consts::PI * freq * (i as f64 + shift as f64) / n as f64).sin()
            })
            .collect();

        let dtw_dist = dtw_distance(&sine_a, &sine_b);

        // Euclidean distance (point-by-point) for comparison.
        let euclidean: f64 = sine_a
            .iter()
            .zip(sine_b.iter())
            .map(|(a, b)| (a - b).powi(2))
            .sum();

        // DTW should find a much better alignment than naive Euclidean.
        assert!(
            dtw_dist < euclidean * 0.5,
            "DTW ({dtw_dist:.4}) should be much less than Euclidean ({euclidean:.4})"
        );
    }

    // -----------------------------------------------------------------------
    // fast_dtw
    // -----------------------------------------------------------------------

    #[test]
    fn fast_dtw_identical_zero() {
        let seq = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let dist = fast_dtw(&seq, &seq, 2);
        assert!(dist.abs() < EPS, "Expected 0.0, got {dist}");
    }

    #[test]
    fn fast_dtw_reasonable_approximation() {
        // Generate a longer sequence where FastDTW actually recurses.
        let n = 100;
        let a: Vec<f64> = (0..n).map(|i| (i as f64 * 0.1).sin()).collect();
        let b: Vec<f64> = (0..n).map(|i| ((i as f64 + 3.0) * 0.1).sin()).collect();

        let exact = dtw_distance(&a, &b);
        let approx = fast_dtw(&a, &b, 5);

        // FastDTW should be a reasonable upper bound on exact DTW.
        // It may be slightly higher due to band constraint, but not wildly off.
        assert!(
            approx >= exact * 0.8,
            "FastDTW ({approx:.6}) too low vs exact ({exact:.6})"
        );
        assert!(
            approx <= exact * 5.0,
            "FastDTW ({approx:.6}) too high vs exact ({exact:.6})"
        );
    }

    #[test]
    fn fast_dtw_small_input_falls_back_to_exact() {
        // Sequences shorter than FAST_DTW_MIN_SIZE should produce exact results.
        let a = vec![1.0, 2.0, 3.0];
        let b = vec![1.0, 3.0, 2.0];

        let exact = dtw_distance(&a, &b);
        let fast = fast_dtw(&a, &b, 1);

        assert!(
            (exact - fast).abs() < EPS,
            "Small input: exact ({exact}) != fast ({fast})"
        );
    }

    // -----------------------------------------------------------------------
    // apply_warp
    // -----------------------------------------------------------------------

    #[test]
    fn apply_warp_identity_path() {
        let signal = vec![10.0, 20.0, 30.0, 40.0];
        let path: Vec<(usize, usize)> = (0..4).map(|i| (i, i)).collect();
        let warped = apply_warp(&signal, &path, 4);
        assert_eq!(warped.len(), 4);
        for (a, b) in signal.iter().zip(warped.iter()) {
            assert!((a - b).abs() < EPS);
        }
    }

    #[test]
    fn apply_warp_stretching() {
        // Path maps signal[0] -> out[0,1], signal[1] -> out[2,3]
        let signal = vec![10.0, 20.0];
        let path = vec![(0, 0), (0, 1), (1, 2), (1, 3)];
        let warped = apply_warp(&signal, &path, 4);
        assert_eq!(warped, vec![10.0, 10.0, 20.0, 20.0]);
    }

    #[test]
    fn apply_warp_compression() {
        // Path maps signal[0,1] -> out[0], signal[2,3] -> out[1]
        let signal = vec![10.0, 20.0, 30.0, 40.0];
        let path = vec![(0, 0), (1, 0), (2, 1), (3, 1)];
        let warped = apply_warp(&signal, &path, 2);
        // out[0] = avg(10, 20) = 15, out[1] = avg(30, 40) = 35
        assert!((warped[0] - 15.0).abs() < EPS);
        assert!((warped[1] - 35.0).abs() < EPS);
    }

    #[test]
    fn apply_warp_empty_target() {
        let signal = vec![1.0, 2.0];
        let path = vec![(0, 0), (1, 1)];
        let warped = apply_warp(&signal, &path, 0);
        assert!(warped.is_empty());
    }

    // -----------------------------------------------------------------------
    // Internal helpers
    // -----------------------------------------------------------------------

    #[test]
    fn coarsen_even_length() {
        let seq = vec![1.0, 3.0, 5.0, 7.0];
        let c = coarsen(&seq);
        assert_eq!(c, vec![2.0, 6.0]);
    }

    #[test]
    fn coarsen_odd_length() {
        let seq = vec![1.0, 3.0, 5.0];
        let c = coarsen(&seq);
        assert_eq!(c, vec![2.0, 5.0]);
    }

    #[test]
    fn dtw_align_and_distance_agree() {
        let a = vec![1.0, 4.0, 2.0, 7.0, 3.0];
        let b = vec![2.0, 5.0, 3.0, 8.0];

        let dist_only = dtw_distance(&a, &b);
        let result = dtw_align(&a, &b);

        assert!(
            (dist_only - result.distance).abs() < EPS,
            "dtw_distance ({dist_only}) != dtw_align.distance ({})",
            result.distance
        );
    }
}
