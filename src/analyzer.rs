// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Everything about a track at once, fed in chunks as a Web Worker receives them.

use crate::fingerprint::Fingerprinter;
use crate::key::{Key, analyze_key};
use crate::mono::mix_into;
use crate::peaks::{POINTS_PER_SECOND, PeakMeter, Peaks};
use crate::tempo::{Tempo, tempo_of};
use crate::{MAX_SECONDS, Result, TrackError, finite_samples, frames, require};
use serde::Serialize;

/// Frames of a pushed chunk mixed at a time, so that the part beyond the limit of
/// [`Analyzer::with_max_seconds`] needs at most this much room.
const PART_FRAMES: usize = 65_536;

/// The analysis of a whole track.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Analysis {
    /// The key to keep the results under ([`Fingerprinter`]).
    pub fingerprint: String,
    /// The sample rate, in Hz.
    pub sample_rate: u32,
    /// The number of channels.
    pub channels: u32,
    /// The number of frames.
    pub frames: u64,
    /// The length, `frames / sample_rate` seconds.
    pub duration_s: f64,
    /// The waveform overview.
    pub peaks: Peaks,
    /// The tempo and grid; `None` when the tracker found none or refused the audio (silence).
    pub tempo: Option<Tempo>,
    /// The key; `None` when none was found or the audio was refused.
    pub key: Option<Key>,
}

/// The analysis of a track whose samples arrive in chunks: [`push`](Self::push) interleaved
/// chunks of any length in order, then [`finish`](Self::finish). The fingerprint and the
/// peaks are computed as the chunks arrive; the mono mix is kept for the tempo and the key,
/// which are found in `finish`, from the whole track or from its start
/// ([`with_max_seconds`](Self::with_max_seconds)).
#[derive(Clone)]
pub struct Analyzer {
    sample_rate: u32,
    channels: usize,
    print: Fingerprinter,
    meter: PeakMeter,
    /// The mono mix of the first `keep` frames.
    mono: Vec<f32>,
    /// The most frames of the mono mix kept for the tempo and the key.
    keep: usize,
    /// The mono mix of a part of a chunk that goes past `keep` (at most [`PART_FRAMES`]).
    chunk: Vec<f32>,
    /// Frames pushed so far.
    frames: u64,
}

impl Analyzer {
    /// An analysis of `channels` interleaved channels at `sr`, with [`POINTS_PER_SECOND`]
    /// waveform points a second.
    pub fn new(sr: u32, channels: usize) -> Result<Self> {
        Self::with_points_per_second(sr, channels, POINTS_PER_SECOND)
    }

    /// The same with `points_per_second` waveform points a second.
    pub fn with_points_per_second(
        sr: u32,
        channels: usize,
        points_per_second: f64,
    ) -> Result<Self> {
        Ok(Self {
            sample_rate: sr,
            channels,
            print: Fingerprinter::new(sr, channels)?,
            meter: PeakMeter::new(sr, points_per_second)?,
            mono: Vec::new(),
            keep: usize::MAX,
            chunk: Vec::new(),
            frames: 0,
        })
    }

    /// The same analysis with the tempo and the key found on the first `seconds` of the track
    /// only (on all of it when it is shorter). Their memory then stays that of `seconds` of
    /// audio however long the track is: the mono mix kept and stratum-dsp's working memory
    /// (`analysis:WASM-MEMORY`). The peaks and the fingerprint still cover the whole track,
    /// the phases of the tempo corrections are chosen on the whole track's peaks, and the grid
    /// runs on over the rest at the tempo found (a later change of tempo is not followed).
    /// Frames already pushed beyond the limit are dropped from the mono mix.
    pub fn with_max_seconds(mut self, seconds: f64) -> Result<Self> {
        require(
            seconds.is_finite() && seconds > 0.0 && seconds <= MAX_SECONDS,
            "seconds",
            seconds,
            "a finite number of seconds greater than 0, at most MAX_SECONDS (1e9)",
        )?;
        // Saturates where usize is 32 bits (WebAssembly); no track is that long.
        self.keep = (seconds * f64::from(self.sample_rate)).ceil() as usize;
        self.mono.truncate(self.keep);
        Ok(self)
    }

    /// Room for `frames` more frames, so that pushing them does not reallocate (pass the
    /// track's length when it is known).
    pub fn reserve(&mut self, frames: usize) {
        self.mono
            .reserve(frames.min(self.keep.saturating_sub(self.mono.len())));
        self.meter.reserve(frames);
    }

    /// The number of frames pushed so far.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Adds interleaved samples: whole frames, finite values only. On an error nothing is
    /// added.
    pub fn push(&mut self, x: &[f32]) -> Result<()> {
        let n = frames(x.len(), self.channels)?;
        finite_samples(x)?;
        self.print.feed(x);
        for part in x.chunks(PART_FRAMES * self.channels) {
            let start = self.mono.len();
            let room = self.keep.saturating_sub(start);
            if room >= part.len() / self.channels {
                // All of it is kept: mix straight into the kept mix, with no copy.
                mix_into(part, self.channels, &mut self.mono);
                self.meter.feed(&self.mono[start..])?;
            } else {
                self.chunk.clear();
                mix_into(part, self.channels, &mut self.chunk);
                self.mono.extend_from_slice(&self.chunk[..room]);
                self.meter.feed(&self.chunk)?;
            }
        }
        self.frames += n as u64;
        Ok(())
    }

    /// The analysis of everything pushed.
    pub fn finish(self) -> Result<Analysis> {
        // Only a refusal by the analyser (silence, too little audio) means "none"; any other
        // error is passed on.
        fn found<T>(r: Result<Option<T>>) -> Result<Option<T>> {
            match r {
                Err(TrackError::Analyser(_)) => Ok(None),
                other => other,
            }
        }
        let peaks = self.meter.finish();
        let tempo = found(tempo_of(&self.mono, self.sample_rate, Some(&peaks)))?;
        let key = found(analyze_key(&self.mono, self.sample_rate))?;
        Ok(Analysis {
            fingerprint: self.print.finish(),
            sample_rate: self.sample_rate,
            channels: self.channels as u32,
            frames: self.frames,
            duration_s: self.frames as f64 / f64::from(self.sample_rate),
            peaks,
            tempo,
            key,
        })
    }
}

/// The analysis of the whole interleaved buffer `x` (`channels` channels at `sr`).
pub fn analyze(x: &[f32], channels: usize, sr: u32) -> Result<Analysis> {
    let mut a = Analyzer::new(sr, channels)?;
    a.reserve(frames(x.len(), channels)?);
    a.push(x)?;
    a.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{band_peaks, fingerprint};

    #[test]
    fn the_parts_agree_with_the_single_functions() {
        let sr = 22_050;
        let x: Vec<f32> = (0..2 * 3 * sr as usize)
            .map(|i| ((i as f32) * 0.013).sin() * if i % 4410 < 300 { 0.9 } else { 0.1 })
            .collect();
        let whole = analyze(&x, 2, sr).unwrap();
        let mut a = Analyzer::new(sr, 2).unwrap();
        for c in x.chunks(2 * 999) {
            a.push(c).unwrap();
        }
        assert_eq!(a.frames(), 3 * u64::from(sr));
        assert_eq!(a.finish().unwrap(), whole);
        assert_eq!(whole.fingerprint, fingerprint(&x, 2, sr).unwrap());
        assert_eq!(
            whole.peaks,
            band_peaks(&x, 2, sr, POINTS_PER_SECOND).unwrap()
        );
        assert_eq!((whole.frames, whole.duration_s), (66_150, 3.0));
    }

    #[test]
    fn the_limit_keeps_the_start() {
        // Clicks at 120 bpm for 12 s, then 4 s at 150 bpm.
        let sr = 22_050;
        let x: Vec<f32> = (0..16 * sr as usize)
            .map(|i| {
                let hop = if i < 12 * sr as usize { 11_025 } else { 8_820 };
                if i % hop < 200 { 0.8 } else { 0.0 }
            })
            .collect();
        let limited = |s: f64| {
            let mut a = Analyzer::new(sr, 1).unwrap().with_max_seconds(s).unwrap();
            a.reserve(x.len());
            for c in x.chunks(5000) {
                a.push(c).unwrap();
            }
            assert_eq!(
                (a.frames(), a.mono.len()),
                (16 * u64::from(sr), x.len().min(a.keep))
            );
            a.finish().unwrap()
        };
        let whole = analyze(&x, 1, sr).unwrap();
        let start = limited(12.0);
        assert!(
            (start.tempo.as_ref().unwrap().bpm - 120.0).abs() < 0.01,
            "{start:?}"
        );
        assert_eq!(
            (&start.fingerprint, &start.peaks),
            (&whole.fingerprint, &whole.peaks)
        );
        assert_eq!(limited(100.0), whole);
        let a = Analyzer::new(sr, 1).unwrap();
        assert!(a.clone().with_max_seconds(0.0).is_err());
        assert!(a.clone().with_max_seconds(f64::NAN).is_err());
        assert!(a.with_max_seconds(2e9).is_err());
    }

    #[test]
    fn silence_has_no_tempo_or_key() {
        let a = analyze(&vec![0.0; 44_100], 1, 44_100).unwrap();
        assert!(a.tempo.is_none() && a.key.is_none());
        assert_eq!(a.peaks.values.len(), 300);
        let mut b = Analyzer::new(44_100, 2).unwrap();
        assert!(b.push(&[0.0, 1.0, 0.5]).is_err());
        assert!(b.push(&[0.0, f32::NAN]).is_err());
        assert_eq!(b.frames(), 0);
        assert!(analyze(&[], 1, 44_100).unwrap().tempo.is_none());
    }
}
