// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Waveform peaks per band: the largest level of each band of mixing-core's three-band split
//! in each short window, for drawing a whole track.

use crate::mono::mix_into;
use crate::{Result, finite_samples, frames, require, sample_rate};
use mixing_core::Split;
use serde::Serialize;

/// The default number of points per second of the waveform overview: one every 10 ms.
pub const POINTS_PER_SECOND: f64 = 100.0;

/// Frames converted to `f64` and split at a time.
const CHUNK: usize = 1024;

/// The waveform overview of a track: three peaks for each point.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Peaks {
    /// The sample rate of the audio, in Hz.
    pub sample_rate: u32,
    /// Frames per point: `round(sample_rate / points_per_second)` of the request, at least 1.
    pub hop: usize,
    /// The points per second this gives, `sample_rate / hop`.
    pub points_per_second: f64,
    /// `[low, mid, high]` for each point in turn. Point `i` covers frames `i·hop` to
    /// `(i + 1)·hop − 1` (the last point may cover fewer); each value is the largest absolute
    /// sample of that band of the mono mix in those frames. There are `ceil(frames / hop)`
    /// points.
    pub values: Vec<f32>,
}

impl Peaks {
    /// The onset strength of each point: how much the peaks rose from the point before,
    /// summed over the three bands (a band that falls adds nothing; the first point rises
    /// from silence). Notes and drum hits start where it is large.
    pub fn onsets(&self) -> Vec<f32> {
        let mut before = [0.0_f32; 3];
        self.values
            .chunks_exact(3)
            .map(|p| {
                let rise = p.iter().zip(before).map(|(&v, b)| (v - b).max(0.0)).sum();
                before.copy_from_slice(p);
                rise
            })
            .collect()
    }
}

/// Frames per point for `points_per_second` points a second at `sr`.
fn hop_for(sr: u32, points_per_second: f64) -> Result<usize> {
    let sr = f64::from(sample_rate(sr)?);
    require(
        points_per_second.is_finite() && points_per_second > 0.0 && points_per_second <= sr,
        "points_per_second",
        points_per_second,
        "a finite number greater than 0 and at most sr",
    )?;
    Ok(((sr / points_per_second).round() as usize).max(1))
}

/// Peaks per band, computed as mono audio streams in: [`push`](Self::push) any number of
/// chunks of any length, then [`finish`](Self::finish). The result does not depend on how
/// the audio is cut into chunks.
#[derive(Clone, Debug)]
pub struct PeakMeter {
    split: Split,
    sample_rate: u32,
    hop: usize,
    /// Frames already in the current point.
    filled: usize,
    /// The current point's peaks so far.
    current: [f64; 3],
    values: Vec<f32>,
    /// Working buffers: one chunk as `f64`, and its three bands.
    x: Vec<f64>,
    bands: [Vec<f64>; 3],
}

impl PeakMeter {
    /// A meter for mono audio at `sr` with `points_per_second` points a second
    /// ([`POINTS_PER_SECOND`] is the usual choice).
    pub fn new(sr: u32, points_per_second: f64) -> Result<Self> {
        let hop = hop_for(sr, points_per_second)?;
        Ok(Self {
            split: Split::new(sr, 1)?,
            sample_rate: sr,
            hop,
            filled: 0,
            current: [0.0; 3],
            values: Vec::new(),
            x: vec![0.0; CHUNK],
            bands: [vec![0.0; CHUNK], vec![0.0; CHUNK], vec![0.0; CHUNK]],
        })
    }

    /// Room for the points of `frames` more frames, so that pushing them does not reallocate.
    pub fn reserve(&mut self, frames: usize) {
        self.values.reserve(3 * frames.div_ceil(self.hop));
    }

    /// Adds mono samples (finite values only).
    pub fn push(&mut self, mono: &[f32]) -> Result<()> {
        finite_samples(mono)?;
        self.feed(mono)
    }

    /// Adds mono samples that are already checked.
    pub(crate) fn feed(&mut self, mono: &[f32]) -> Result<()> {
        for chunk in mono.chunks(CHUNK) {
            let n = chunk.len();
            for (d, &s) in self.x.iter_mut().zip(chunk) {
                *d = f64::from(s);
            }
            let [low, mid, high] = &mut self.bands;
            self.split
                .process(&self.x[..n], &mut low[..n], &mut mid[..n], &mut high[..n])?;
            let mut i = 0;
            while i < n {
                let take = (self.hop - self.filled).min(n - i);
                for (peak, band) in self.current.iter_mut().zip(&self.bands) {
                    *peak = band[i..i + take].iter().fold(*peak, |m, v| m.max(v.abs()));
                }
                self.filled += take;
                i += take;
                if self.filled == self.hop {
                    self.close_point();
                }
            }
        }
        Ok(())
    }

    /// Stores the current point and starts the next.
    fn close_point(&mut self) {
        self.values.extend(self.current.map(|v| v as f32));
        self.current = [0.0; 3];
        self.filled = 0;
    }

    /// The peaks of everything pushed (a last, shorter point included).
    pub fn finish(mut self) -> Peaks {
        if self.filled > 0 {
            self.close_point();
        }
        Peaks {
            sample_rate: self.sample_rate,
            hop: self.hop,
            points_per_second: f64::from(self.sample_rate) / self.hop as f64,
            values: self.values,
        }
    }
}

/// The peaks per band of the whole interleaved buffer `x` (`channels` channels at `sr`), with
/// `points_per_second` points a second, from its mono mix ([`mono_mix`](crate::mono_mix)).
pub fn band_peaks(x: &[f32], channels: usize, sr: u32, points_per_second: f64) -> Result<Peaks> {
    let n = frames(x.len(), channels)?;
    finite_samples(x)?;
    let mut meter = PeakMeter::new(sr, points_per_second)?;
    meter.reserve(n);
    let mut mono = Vec::with_capacity(CHUNK);
    for chunk in x.chunks(CHUNK * channels) {
        mono.clear();
        mix_into(chunk, channels, &mut mono);
        meter.feed(&mono)?;
    }
    Ok(meter.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_and_rate() {
        let p = band_peaks(&vec![0.0; 2 * 1000], 2, 8000, 100.0).unwrap();
        assert_eq!((p.hop, p.values.len()), (80, 3 * 13));
        assert_eq!(p.points_per_second, 100.0);
        let p = band_peaks(&[0.0; 10], 1, 44_100, 300.0).unwrap();
        assert_eq!((p.hop, p.values.len()), (147, 3));
        assert!(band_peaks(&[], 1, 44_100, 100.0).unwrap().values.is_empty());
        assert!(band_peaks(&[0.0], 1, 8000, 0.0).is_err());
        assert!(band_peaks(&[0.0], 1, 8000, 8001.0).is_err());
        assert!(band_peaks(&[0.0], 1, 4000, 100.0).is_err());
        let p = Peaks {
            values: vec![0.5, 0.0, 0.25, 0.25, 0.5, 0.5, 1.0, 0.5, 0.0],
            ..p
        };
        assert_eq!(p.onsets(), vec![0.75, 0.75, 0.75]);
    }

    #[test]
    fn chunking_does_not_matter_and_bands_follow_the_tone() {
        let sr = 48_000;
        // 60 Hz for 0.5 s, then 6 kHz for 0.5 s.
        let x: Vec<f32> = (0..sr as usize)
            .map(|i| {
                let f = if i < 24_000 { 60.0 } else { 6000.0 };
                (0.8 * (std::f64::consts::TAU * f * i as f64 / f64::from(sr)).sin()) as f32
            })
            .collect();
        let whole = band_peaks(&x, 1, sr, 100.0).unwrap();
        let mut m = PeakMeter::new(sr, 100.0).unwrap();
        for c in x.chunks(777) {
            m.push(c).unwrap();
        }
        assert_eq!(m.finish(), whole);
        let point = |i: usize| &whole.values[3 * i..3 * i + 3];
        let [low, mid, high] = point(30) else {
            panic!()
        };
        assert!(
            *low > 0.75 && *mid < 0.1 && *high < 0.01,
            "{low} {mid} {high}"
        );
        let [low, mid, high] = point(80) else {
            panic!()
        };
        assert!(
            *high > 0.7 && *mid < 0.2 && *low < 0.01,
            "{low} {mid} {high}"
        );
    }
}
