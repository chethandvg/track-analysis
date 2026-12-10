// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! The beat grid of a track and the corrections a person makes to it.

use crate::peaks::Peaks;
use crate::tempo::scaled_bpm;
use crate::{Result, require, time_value};
use serde::Serialize;

/// Beats in a bar. Every grid here is in 4/4.
pub const BEATS_PER_BAR: u32 = 4;

/// The fastest tempo a grid accepts, in bpm (a beat every 60 ms).
pub const MAX_GRID_BPM: f64 = 1000.0;

/// The largest time, in seconds, that a grid takes as a beat, a shift or a tap (about 31
/// years): far beyond any track, and small enough that beat numbers stay exact.
pub const MAX_SECONDS: f64 = 1e9;

/// The fewest taps [`Grid::from_taps`] accepts.
pub const MIN_TAPS: usize = 2;

/// A steady beat grid: beat `k` (any whole number) is at `first_beat + k · 60 / bpm` seconds,
/// and beat `k` starts a bar when `k − bar_beat` is a multiple of [`BEATS_PER_BAR`].
///
/// It is kept in one form: `0 ≤ first_beat < 60 / bpm` (the first beat at or after the
/// start of the track) and `0 ≤ bar_beat < 4` (the first beat that starts a bar). Every
/// constructor and correction returns that form, and none of them moves a beat or a bar start
/// except as it says (`analysis:GRID-CANONICAL`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Grid {
    first_beat: f64,
    bpm: f64,
    bar_beat: u32,
}

impl Grid {
    /// The grid at `bpm` with a beat at `beat_s` seconds, on which the beat `bar_beat` beats
    /// after that one (0 for that beat itself; negative counts back) starts a bar.
    pub fn new(beat_s: f64, bpm: f64, bar_beat: i64) -> Result<Self> {
        time_value("beat_s", beat_s)?;
        require(
            bpm.is_finite() && bpm > 0.0 && bpm <= MAX_GRID_BPM,
            "bpm",
            bpm,
            "a finite number greater than 0 and at most MAX_GRID_BPM (1000)",
        )?;
        let period = 60.0 / bpm;
        // beat_s is beat k of the grid that starts at `first`; the two fix-ups only undo
        // rounding at the edges of [0, period).
        let mut k = (beat_s / period).floor();
        let mut first = beat_s - k * period;
        if first < 0.0 {
            first += period;
            k -= 1.0;
        }
        if first >= period {
            first -= period;
            k += 1.0;
        }
        let bars = i64::from(BEATS_PER_BAR);
        let k = k.rem_euclid(bars as f64) as i64;
        Ok(Self {
            first_beat: first,
            bpm,
            bar_beat: (k + bar_beat.rem_euclid(bars)).rem_euclid(bars) as u32,
        })
    }

    /// The time of beat 0, the first beat at or after the start: `0 ≤ first_beat < period`.
    pub fn first_beat(&self) -> f64 {
        self.first_beat
    }

    /// The tempo, in beats per minute.
    pub fn bpm(&self) -> f64 {
        self.bpm
    }

    /// The time from one beat to the next, `60 / bpm` seconds.
    pub fn period(&self) -> f64 {
        60.0 / self.bpm
    }

    /// The number of the first beat that starts a bar, 0 to 3.
    pub fn bar_beat(&self) -> u32 {
        self.bar_beat
    }

    /// The time of beat `k` (a fraction gives a place between beats).
    pub fn beat_time(&self, k: f64) -> f64 {
        self.first_beat + k * self.period()
    }

    /// The place of time `t` in beats: 0 at the first beat, 1 at the next, 0.5 half way.
    pub fn beat_position(&self, t: f64) -> f64 {
        (t - self.first_beat) / self.period()
    }

    /// Whether beat `k` starts a bar.
    pub fn is_bar_start(&self, k: i64) -> bool {
        (k - i64::from(self.bar_beat)).rem_euclid(i64::from(BEATS_PER_BAR)) == 0
    }

    /// The time of the first beat that starts a bar.
    pub fn bar_start(&self) -> f64 {
        self.beat_time(f64::from(self.bar_beat))
    }

    /// The grid with every beat moved by `seconds` (later when positive).
    pub fn shifted(&self, seconds: f64) -> Result<Self> {
        time_value("seconds", seconds)?;
        Self::new(self.bar_start() + seconds, self.bpm, 0)
    }

    /// The grid at `num / den` times the tempo, keeping the first bar start in place (it is
    /// still a beat and still starts a bar): [`scaled_at`](Self::scaled_at) through beat 0.
    /// Halving (1/2) keeps every second beat, doubling (2/1) keeps every beat and adds one
    /// between each two.
    pub fn scaled(&self, num: u32, den: u32) -> Result<Self> {
        self.scaled_at(num, den, 0)
    }

    /// The grid at `num / den` times the tempo through beat `beat` of this grid, counted from
    /// its first bar start, which then starts a bar. With `num / den` in lowest terms, beat `j`
    /// counted from that beat stays a beat exactly when `den` divides `j`
    /// (`analysis:GRID-SCALE`), so `beat` 0 to `den − 1` give the `den` different ways the new
    /// beats can lie on the old ones. After a tracker locked onto two thirds of the tempo, for
    /// example, `scaled_at(3, 2, 0)` and `scaled_at(3, 2, 1)` lie half a beat apart, and only
    /// one of them is on the beat; [`best_phase`](Self::best_phase) picks one from the audio.
    pub fn scaled_at(&self, num: u32, den: u32, beat: i64) -> Result<Self> {
        require(num >= 1, "num", f64::from(num), "at least 1")?;
        require(den >= 1, "den", f64::from(den), "at least 1")?;
        let at = self.beat_time(f64::from(self.bar_beat) + beat as f64);
        Self::new(at, scaled_bpm(self.bpm, num, den), 0)
    }

    /// The beat of this grid, counted from its first bar start (0 to `den − 1`), through
    /// which the grid at `num / den` times the tempo ([`scaled_at`](Self::scaled_at)) lands
    /// best on the notes of the track whose waveform overview is `peaks`. Each of the `den`
    /// grids is scored by the mean, over its beats in the track, of the onset strength at the
    /// beat: the rise of the peaks from one point to the next, summed over the three bands,
    /// the largest of the point that holds the beat and its two neighbours. The highest score
    /// wins; a tie goes to the lower beat, so silence gives 0.
    pub fn best_phase(&self, num: u32, den: u32, peaks: &Peaks) -> Result<u32> {
        let onsets = peaks.onsets();
        let (rate, n) = (peaks.points_per_second, onsets.len());
        let end = n as f64 / rate;
        let mut best = (0, f64::NEG_INFINITY);
        // den 0 is refused by scaled_at on the first pass.
        for phase in 0..den.max(1) {
            let g = self.scaled_at(num, den, i64::from(phase))?;
            let (mut sum, mut count) = (0.0, 0_u32);
            for t in (0..)
                .map(|k| g.beat_time(f64::from(k)))
                .take_while(|&t| t < end)
            {
                let i = (t * rate) as usize;
                let near = &onsets[i.saturating_sub(1)..(i + 2).min(n)];
                sum += f64::from(near.iter().fold(0.0_f32, |m, &v| m.max(v)));
                count += 1;
            }
            let score = if count == 0 {
                0.0
            } else {
                sum / f64::from(count)
            };
            if score > best.1 {
                best = (phase, score);
            }
        }
        Ok(best.0)
    }

    /// Half the tempo: `scaled(1, 2)`.
    pub fn halved(&self) -> Result<Self> {
        self.scaled(1, 2)
    }

    /// Double the tempo: `scaled(2, 1)`.
    pub fn doubled(&self) -> Result<Self> {
        self.scaled(2, 1)
    }

    /// The same beats with beat `k` starting a bar.
    pub fn with_bar_start(&self, k: i64) -> Self {
        Self {
            bar_beat: k.rem_euclid(i64::from(BEATS_PER_BAR)) as u32,
            ..*self
        }
    }

    /// The same beats with the beat nearest to time `t` starting a bar ("this is the one").
    pub fn with_bar_start_at(&self, t: f64) -> Result<Self> {
        time_value("t", t)?;
        Ok(self.with_bar_start(self.beat_position(t).round() as i64))
    }

    /// The grid that fits tap times `taps` (seconds, rising) best, with the first tap
    /// starting a bar.
    ///
    /// Each gap between neighbouring taps counts as a whole number of beats: the gap divided
    /// by the median gap, rounded, at least 1. So a missed tap counts as two beats. The beat
    /// times and their numbers then give the period by least squares (a straight line; with
    /// exactly even taps it is their gap and the first tap, `analysis:TAP-FIT`).
    pub fn from_taps(taps: &[f64]) -> Result<Self> {
        require(
            taps.len() >= MIN_TAPS,
            "taps",
            taps.len() as f64,
            "at least MIN_TAPS (2) tap times",
        )?;
        for &t in taps {
            time_value("taps", t)?;
        }
        for w in taps.windows(2) {
            require(
                w[1] > w[0],
                "taps",
                w[1],
                "rising: each tap later than the one before",
            )?;
        }
        let gaps: Vec<f64> = taps.windows(2).map(|w| w[1] - w[0]).collect();
        let step = median(&gaps);
        let mut n = 0.0;
        let beats: Vec<f64> = std::iter::once(0.0)
            .chain(gaps.iter().map(|g| {
                n += (g / step).round().max(1.0);
                n
            }))
            .collect();
        let (period, first) = line(&beats, taps);
        Self::new(first, 60.0 / period, 0)
    }
}

/// The median of a non-empty slice.
fn median(x: &[f64]) -> f64 {
    let mut v = x.to_vec();
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

/// The least-squares line `y = a + b·x` through the points, as `(b, a)`; `x` must not be all
/// one value.
fn line(x: &[f64], y: &[f64]) -> (f64, f64) {
    let n = x.len() as f64;
    let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let (sxy, sxx) = x.iter().zip(y).fold((0.0, 0.0), |(sxy, sxx), (x, y)| {
        (sxy + (x - mx) * (y - my), sxx + (x - mx) * (x - mx))
    });
    let b = sxy / sxx;
    (b, my - b * mx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-12 * b.abs().max(1.0)
    }

    #[test]
    fn one_form() {
        let g = Grid::new(10.3, 120.0, 0).unwrap();
        // 10.3 s is beat 20 of the grid from 0.3 s, and starts a bar: 20 % 4 = 0.
        assert!(close(g.first_beat(), 0.3) && g.bar_beat() == 0, "{g:?}");
        let g = Grid::new(10.3, 120.0, 1).unwrap();
        assert_eq!(g.bar_beat(), 1);
        // -0.2 s is beat -1 of the grid from 0.3 s, so beat 3 starts the first bar.
        let g = Grid::new(-0.2, 120.0, 0).unwrap();
        assert!(close(g.first_beat(), 0.3) && g.bar_beat() == 3, "{g:?}");
        let g = Grid::new(2.0, 120.0, -1).unwrap();
        assert!(g.first_beat() == 0.0 && g.bar_beat() == 3, "{g:?}");
        assert!(g.is_bar_start(3) && g.is_bar_start(-1) && !g.is_bar_start(0));
        assert!(close(g.beat_position(g.beat_time(7.25)), 7.25));
        for bad in [
            Grid::new(0.0, 0.0, 0),
            Grid::new(0.0, 1000.5, 0),
            Grid::new(2e9, 120.0, 0),
        ] {
            assert!(bad.is_err());
        }
        // Rounding at the edge: a beat just below a whole period still lands in [0, period).
        for t in [0.5 - 1e-17, 1.5, 3.0 * (60.0 / 133.0), -1e-300] {
            let g = Grid::new(t, 133.0, 0).unwrap();
            assert!((0.0..g.period()).contains(&g.first_beat()), "{t} {g:?}");
        }
    }

    #[test]
    fn corrections() {
        let g = Grid::new(0.25, 120.0, 2).unwrap(); // bar start at 1.25 s
        assert!(close(g.bar_start(), 1.25));
        let h = g.halved().unwrap();
        assert_eq!(h.bpm(), 60.0);
        assert!(close(h.first_beat(), 0.25) && h.bar_beat() == 1, "{h:?}");
        assert!(close(h.bar_start(), 1.25));
        let d = g.doubled().unwrap();
        assert_eq!(d.bpm(), 240.0);
        // 1.25 s is beat 5 of the doubled grid and still starts a bar; so does 0.25 s.
        assert!(close(d.first_beat(), 0.0) && d.bar_beat() == 1, "{d:?}");
        assert!(d.is_bar_start(5) && close(d.beat_time(5.0), 1.25));
        let t = g.scaled(3, 2).unwrap().scaled(2, 3).unwrap();
        assert!(close(t.bpm(), 120.0) && close(t.first_beat(), 0.25) && t.bar_beat() == 2);
        let s = g.shifted(0.3).unwrap();
        assert!(
            close(s.first_beat(), 0.05) && close(s.bar_start(), 1.55),
            "{s:?}"
        );
        let b = g.with_bar_start_at(2.26).unwrap();
        assert_eq!(b.bar_beat(), 0); // beat 4 at 2.25 s
        assert!(g.scaled(0, 1).is_err() && g.scaled(1, 0).is_err());
        // At 3/2 through the next beat (1.75 s instead of 1.25 s): half a new beat apart.
        let a = g.scaled_at(3, 2, 0).unwrap();
        let b = g.scaled_at(3, 2, 1).unwrap();
        assert_eq!(a, g.scaled(3, 2).unwrap());
        let apart = (b.first_beat() - a.first_beat()).rem_euclid(b.period());
        assert!(close(apart, 0.5 * b.period()) && close(b.bar_start(), 1.75 - 4.0 / 3.0));
        assert!(close(g.scaled_at(1, 2, -1).unwrap().bar_start(), 0.75));
        assert!(g.scaled_at(1, 2, 3_000_000_000).is_err());
        assert!(Grid::new(0.0, 600.0, 0).unwrap().doubled().is_err());
    }

    #[test]
    fn phase_from_the_notes() {
        // A hit every 0.5 s from 0.2 s (120 bpm) for 30 s, as peaks at 100 points a second.
        let mut values = vec![0.0_f32; 3 * 3000];
        for k in 0..60 {
            values[3 * (20 + 50 * k)] = 1.0;
        }
        let peaks = Peaks {
            sample_rate: 44_100,
            hop: 441,
            points_per_second: 100.0,
            values,
        };
        // Trackers locked onto 2/3, double and 3/4 of the tempo, each with its first bar
        // start between two hits: the right grid goes through the next beat (3/2, 1/2) or
        // the one after (4/3).
        let at_2_3 = Grid::new(0.95, 80.0, 0).unwrap();
        let at_2 = Grid::new(0.45, 240.0, 0).unwrap();
        let at_3_4 = Grid::new(0.2 + 2.0 / 3.0, 90.0, 0).unwrap();
        for (g, num, den, phase) in [(at_2_3, 3, 2, 1), (at_2, 1, 2, 1), (at_3_4, 4, 3, 2)] {
            assert_eq!(g.best_phase(num, den, &peaks).unwrap(), phase, "{g:?}");
            let right = g.scaled_at(num, den, phase.into()).unwrap();
            assert!(
                close(right.bpm(), 120.0) && close(right.first_beat(), 0.2),
                "{right:?}"
            );
        }
        assert_eq!(at_2.best_phase(2, 1, &peaks).unwrap(), 0);
        assert!(at_2.best_phase(1, 0, &peaks).is_err());
        let silence = Peaks {
            values: vec![0.0; 300],
            ..peaks
        };
        assert_eq!(at_2_3.best_phase(3, 2, &silence).unwrap(), 0);
    }

    #[test]
    fn taps() {
        let g = Grid::from_taps(&[1.0, 1.5]).unwrap();
        assert!(close(g.bpm(), 120.0) && close(g.first_beat(), 0.0) && g.bar_beat() == 2);
        // Jittered taps at 124 bpm with three missed beats.
        let p = 60.0 / 124.0;
        let taps: Vec<f64> = (0..40)
            .filter(|k| k % 13 != 5)
            .map(|k| 3.0 + f64::from(k) * p + if k % 2 == 0 { 0.012 } else { -0.012 })
            .collect();
        let g = Grid::from_taps(&taps).unwrap();
        assert!((g.bpm() - 124.0).abs() < 0.05, "{g:?}");
        let k = g.beat_position(3.0).round();
        assert!(
            g.is_bar_start(k as i64) && (g.beat_time(k) - 3.0).abs() < 0.01,
            "{g:?}"
        );
        assert!(Grid::from_taps(&[1.0]).is_err());
        assert!(Grid::from_taps(&[1.0, 1.0]).is_err());
        assert!(Grid::from_taps(&[1.0, f64::NAN]).is_err());
    }
}
