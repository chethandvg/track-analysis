// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Scores an estimate against a track's answers: tempo error and octave errors, beat-grid
//! offsets and F-measure, and a straight-line grid fitted through a list of beats.

use serde::Serialize;

/// Tolerance of the beat F-measure, seconds (the usual 70 ms).
pub const F_TOLERANCE_S: f64 = 0.070;
/// Relative tolerance of a tempo match (the usual 4 %, "Accuracy1").
pub const TEMPO_TOLERANCE: f64 = 0.04;

/// How an estimated tempo relates to the true one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TempoClass {
    /// Within 4 % of the true tempo.
    Ok,
    /// Within 4 % of half the true tempo.
    Half,
    /// Within 4 % of double the true tempo.
    Double,
    /// Within 4 % of 2/3, 3/2, 1/3 or 3 times the true tempo.
    Third,
    /// Anything else.
    Other,
    /// No tempo reported.
    None,
}

impl TempoClass {
    /// Lower-case label for tables.
    pub fn label(self) -> &'static str {
        match self {
            TempoClass::Ok => "ok",
            TempoClass::Half => "half",
            TempoClass::Double => "double",
            TempoClass::Third => "x2/3 or x3/2",
            TempoClass::Other => "other",
            TempoClass::None => "none",
        }
    }
}

/// The tempo score of one estimate.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct TempoScore {
    /// Estimate minus truth, bpm (NaN without an estimate).
    pub err_bpm: f64,
    /// Octave or other class.
    pub class: TempoClass,
}

/// Scores an estimated tempo.
pub fn tempo(truth: f64, est: Option<f64>) -> TempoScore {
    let Some(est) = est.filter(|e| e.is_finite() && *e > 0.0) else {
        return TempoScore {
            err_bpm: f64::NAN,
            class: TempoClass::None,
        };
    };
    let near = |factor: f64| (est / (truth * factor) - 1.0).abs() <= TEMPO_TOLERANCE;
    let class = if near(1.0) {
        TempoClass::Ok
    } else if near(0.5) {
        TempoClass::Half
    } else if near(2.0) {
        TempoClass::Double
    } else if [2.0 / 3.0, 1.5, 1.0 / 3.0, 3.0].into_iter().any(near) {
        TempoClass::Third
    } else {
        TempoClass::Other
    };
    TempoScore {
        err_bpm: est - truth,
        class,
    }
}

/// How a list of estimated beats lines up with the true grid.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct GridScore {
    /// The first estimated beat minus the true beat nearest to it, milliseconds.
    pub first_ms: f64,
    /// Which true beat (from 0) the first estimated beat is nearest to.
    pub first_index: usize,
    /// Median over all estimated beats of (estimate - nearest true beat), milliseconds.
    pub median_ms: f64,
    /// Largest |estimate - nearest true beat|, milliseconds.
    pub max_abs_ms: f64,
    /// Beat F-measure at +-70 ms, 0 to 1.
    pub f_measure: f64,
    /// Estimated beats inside the file.
    pub n_est: usize,
}

/// Index of the true beat nearest to `t` and the signed distance to it.
fn nearest(truth: &[f64], t: f64) -> (usize, f64) {
    let i = truth.partition_point(|&b| b < t);
    [i.saturating_sub(1), i.min(truth.len() - 1)]
        .into_iter()
        .map(|j| (j, t - truth[j]))
        .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .expect("two candidates")
}

/// Scores estimated beat times (seconds) against the true beats; `None` when either list
/// is empty. Estimates outside the file, and those more than half a beat before the first
/// true beat (a grid carried back into leading silence), are ignored.
pub fn grid(truth: &[f64], est: &[f64], duration_s: f64) -> Option<GridScore> {
    let half_beat = truth.get(1).map_or(0.0, |b| 0.5 * (b - truth[0]));
    let start = truth.first().map_or(0.0, |b| (b - half_beat).max(0.0));
    let est: Vec<f64> = est
        .iter()
        .copied()
        .filter(|t| (start..duration_s).contains(t))
        .collect();
    if truth.is_empty() || est.is_empty() {
        return None;
    }
    let offsets: Vec<(usize, f64)> = est.iter().map(|&t| nearest(truth, t)).collect();
    let mut signed: Vec<f64> = offsets.iter().map(|o| o.1).collect();
    signed.sort_by(f64::total_cmp);
    let max_abs = signed.iter().fold(0.0_f64, |m, d| m.max(d.abs()));
    // One-to-one matches within the tolerance, both lists sorted.
    let (mut matched, mut j) = (0usize, 0usize);
    for &b in truth {
        while j < est.len() && est[j] < b - F_TOLERANCE_S {
            j += 1;
        }
        if j < est.len() && (est[j] - b).abs() <= F_TOLERANCE_S {
            matched += 1;
            j += 1;
        }
    }
    let (p, r) = (
        matched as f64 / est.len() as f64,
        matched as f64 / truth.len() as f64,
    );
    let f = if matched == 0 {
        0.0
    } else {
        2.0 * p * r / (p + r)
    };
    Some(GridScore {
        first_ms: offsets[0].1 * 1e3,
        first_index: offsets[0].0,
        median_ms: median_sorted(&signed) * 1e3,
        max_abs_ms: max_abs * 1e3,
        f_measure: f,
        n_est: est.len(),
    })
}

/// The median of a sorted, non-empty slice.
pub fn median_sorted(x: &[f64]) -> f64 {
    let n = x.len();
    if n % 2 == 1 {
        x[n / 2]
    } else {
        0.5 * (x[n / 2 - 1] + x[n / 2])
    }
}
