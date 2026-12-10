// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! The tempo from stratum-dsp's tracker, its beat grid, and the related tempos offered as
//! corrections.

use crate::grid::Grid;
use crate::peaks::{POINTS_PER_SECOND, Peaks, band_peaks};
use crate::{Result, finite_samples, require, sample_rate};
use serde::Serialize;
use stratum_dsp::{AnalysisConfig, analyze_bpm};

/// The slowest tempo offered as an alternative, in bpm: stratum-dsp's own lower search limit.
pub const MIN_BPM: f64 = 40.0;

/// The fastest tempo offered as an alternative, in bpm: stratum-dsp's own upper search limit.
pub const MAX_BPM: f64 = 240.0;

/// The tempo corrections offered, as `(num, den)`: the tempo times `num / den`. Half and
/// double come first, then 2/3 and 3/2, then 3/4 and 4/3. With each ratio its inverse is in
/// the list (`analysis:TEMPO-RATIOS`), so a tracker that read `r` times the true tempo is
/// corrected by the alternative `1 / r`. On the rendered test set every misread was double
/// (corrected by 1/2), two thirds (3/2) or three quarters (4/3).
pub const TEMPO_RATIOS: [(u32, u32); 6] = [(1, 2), (2, 1), (2, 3), (3, 2), (3, 4), (4, 3)];

/// A related tempo offered as a correction.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Alternative {
    /// The tempo, `bpm · num / den`.
    pub bpm: f64,
    /// The ratio's numerator.
    pub num: u32,
    /// The ratio's denominator. [`Grid::scaled_at`] with `num` and `den` makes the grid.
    pub den: u32,
}

/// A related tempo offered as a correction of a track's grid, with the grid it gives.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Correction {
    /// The tempo, `bpm · num / den`.
    pub bpm: f64,
    /// The ratio's numerator.
    pub num: u32,
    /// The ratio's denominator.
    pub den: u32,
    /// The beat of the tracker's grid, counted from its first bar start (0 to `den − 1`),
    /// that the corrected grid goes through: the one whose beats land best on the track's
    /// notes ([`Grid::best_phase`]). The other choices are the tracker's grid
    /// `scaled_at(num, den, phase)` with another `phase`.
    pub phase: u32,
    /// The corrected grid: the tracker's grid `scaled_at(num, den, phase)`.
    pub grid: Grid,
}

/// The tempo of a track.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tempo {
    /// The tempo the tracker found, in bpm.
    pub bpm: f64,
    /// The tracker's confidence in it, 0 to 1.
    pub confidence: f64,
    /// The grid: the tracker's tempo, through the tracker's first beat (carried back to the
    /// start of the track), with that beat taken as a bar start until the person sets one.
    pub grid: Grid,
    /// The related tempos, in the order of [`TEMPO_RATIOS`], each with its grid.
    pub alternatives: Vec<Correction>,
}

/// `bpm · num / den`, the one formula for a scaled tempo (alternatives and grids alike).
pub(crate) fn scaled_bpm(bpm: f64, num: u32, den: u32) -> f64 {
    bpm * f64::from(num) / f64::from(den)
}

/// The tempos related to `bpm` by [`TEMPO_RATIOS`] that lie from [`MIN_BPM`] to [`MAX_BPM`].
pub fn tempo_alternatives(bpm: f64) -> Result<Vec<Alternative>> {
    require(
        bpm.is_finite() && bpm > 0.0,
        "bpm",
        bpm,
        "a finite number greater than 0",
    )?;
    Ok(TEMPO_RATIOS
        .iter()
        .map(|&(num, den)| Alternative {
            bpm: scaled_bpm(bpm, num, den),
            num,
            den,
        })
        .filter(|a| (MIN_BPM..=MAX_BPM).contains(&a.bpm))
        .collect())
}

/// The tempo and grid of mono audio `mono` at `sr`, or `None` when the tracker finds none.
/// Each alternative comes with its grid, in the phase that lands best on the notes of `mono`
/// ([`Correction::phase`]).
///
/// stratum-dsp says it is tuned at 44.1 kHz; feed that rate when the decoder allows. Errors:
/// a bad sample rate or sample, and audio the tracker refuses (all silence, for example).
pub fn analyze_tempo(mono: &[f32], sr: u32) -> Result<Option<Tempo>> {
    tempo_of(mono, sr, None)
}

/// [`analyze_tempo`], with the phases of the corrections chosen on `peaks` when given (the
/// whole track's, when `mono` is only its start) and on the peaks of `mono` otherwise.
pub(crate) fn tempo_of(mono: &[f32], sr: u32, peaks: Option<&Peaks>) -> Result<Option<Tempo>> {
    sample_rate(sr)?;
    finite_samples(mono)?;
    let t = analyze_bpm(mono, sr, &AnalysisConfig::default())?;
    let bpm = f64::from(t.bpm);
    let Some(&first) = t.beat_grid.beats.first() else {
        return Ok(None);
    };
    if !(bpm.is_finite() && bpm > 0.0) {
        return Ok(None);
    }
    // The tracker's first beat starts a bar until the person says otherwise: on the rendered
    // test set it was the true first beat on 18 of 19 tracks (a later beat after a quiet
    // intro), where the first beat of the carried-back grid was wrong whenever the music
    // starts more than a beat into the file. A halved grid keeps this beat too.
    let grid = Grid::new(f64::from(first), bpm, 0)?;
    let own;
    let peaks = match peaks {
        Some(p) => p,
        None => {
            own = band_peaks(mono, 1, sr, POINTS_PER_SECOND)?;
            &own
        }
    };
    let alternatives = tempo_alternatives(bpm)?
        .into_iter()
        .map(|a| {
            let phase = grid.best_phase(a.num, a.den, peaks)?;
            Ok(Correction {
                bpm: a.bpm,
                num: a.num,
                den: a.den,
                phase,
                grid: grid.scaled_at(a.num, a.den, i64::from(phase))?,
            })
        })
        .collect::<Result<_>>()?;
    Ok(Some(Tempo {
        bpm,
        confidence: f64::from(t.bpm_confidence),
        grid,
        alternatives,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alternatives_stay_in_range() {
        let a = tempo_alternatives(110.0).unwrap();
        let got: Vec<(f64, u32, u32)> = a.iter().map(|a| (a.bpm, a.num, a.den)).collect();
        assert_eq!(
            got,
            vec![
                (55.0, 1, 2),
                (220.0, 2, 1),
                (110.0 * 2.0 / 3.0, 2, 3),
                (165.0, 3, 2),
                (82.5, 3, 4),
                (110.0 * 4.0 / 3.0, 4, 3)
            ]
        );
        let a = tempo_alternatives(200.0).unwrap();
        let got: Vec<f64> = a.iter().map(|a| a.bpm).collect();
        assert_eq!(got, vec![100.0, 200.0 * 2.0 / 3.0, 150.0]);
        assert!(tempo_alternatives(0.0).is_err() && tempo_alternatives(f64::NAN).is_err());
    }

    #[test]
    fn clicks_at_120() {
        let sr = 44_100;
        let x: Vec<f32> = (0..20 * sr as usize)
            .map(|i| {
                let k = i % 22_050;
                if k < 400 {
                    0.9 * (-(k as f32) / 80.0).exp()
                } else {
                    0.0
                }
            })
            .collect();
        let t = analyze_tempo(&x, sr).unwrap().unwrap();
        assert!((t.bpm - 120.0).abs() < 0.01, "{t:?}");
        assert!(
            t.grid.first_beat() < 0.01 && t.grid.bar_beat() == 0,
            "{t:?}"
        );
        assert_eq!(t.alternatives.len(), 6);
        for c in &t.alternatives {
            assert_eq!(
                c.grid,
                t.grid.scaled_at(c.num, c.den, c.phase.into()).unwrap()
            );
            assert!(c.phase < c.den && c.grid.bpm() == c.bpm, "{c:?}");
        }
        assert!(analyze_tempo(&vec![0.0; sr as usize], sr).is_err());
    }
}
