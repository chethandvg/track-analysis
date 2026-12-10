// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! # Track analysis
//!
//! Track analysis for a DJ app: waveform peaks per band, tempo with its corrections, beat grid,
//! key and a fingerprint, measured against tracks with known answers.
//!
//! Part of [Frequencies of Life](https://chethandvg.github.io/frequencies-of-life/). Each public function corresponds to
//! claims in `claims.yaml`; the README lists what is proved and how.
//!
//! * **Waveform peaks per band** ([`band_peaks`], [`PeakMeter`]): the largest level of the low,
//!   mid and high band in each window of 1/100 s, from mixing-core's three-band split (the one
//!   split the whole project uses), run over the mono mix of the track ([`mono_mix`]).
//! * **Tempo** ([`analyze_tempo`]): [stratum-dsp](https://crates.io/crates/stratum-dsp)'s tempo
//!   and beat tracker, with the half, double, two-thirds, three-halves, three-quarters and
//!   four-thirds tempos offered as [`tempo_alternatives`], because a tracker can lock onto a
//!   related tempo. Each comes with its grid ([`Correction`]).
//! * **Beat grid** ([`Grid`]): a first beat, the tempo and which beat starts a bar; shifted,
//!   halved, doubled or scaled by any alternative through any of its beats
//!   ([`Grid::scaled_at`]), or fitted to taps ([`Grid::from_taps`]). [`Grid::best_phase`]
//!   chooses from the audio which beat a corrected grid goes through, so that after a misread
//!   by two thirds it lies on the beats and not half a beat off. The tracker's own bar starts
//!   are never used: on the rendered test set they were wrong on 16 of 19 tracks.
//! * **Key** ([`analyze_key`]): stratum-dsp's key, with its confidence and a short name.
//! * **Fingerprint** ([`fingerprint`], [`Fingerprinter`]): a 64-bit hash of the decoded audio as
//!   16-bit samples, so that a track is analysed once and its results kept under this key.
//! * **Everything at once** ([`Analyzer`], [`analyze`]): fed in chunks, as a Web Worker gets them,
//!   with the tempo and the key found on the start of the track only when memory is short
//!   ([`Analyzer::with_max_seconds`]).
//!
//! The tempo and key come from stratum-dsp's `analyze_bpm` and `analyze_key`, never its
//! `analyze_audio`, which panics in WebAssembly (it reads the clock to time itself).
//!
//! ```
//! use track_analysis::{Analyzer, Grid};
//!
//! // Eight seconds of clicks at 120 bpm, mono, 44.1 kHz.
//! let sr = 44_100;
//! let x: Vec<f32> = (0..8 * sr as usize)
//!     .map(|i| if i % 22_050 < 200 { 0.5 } else { 0.0 })
//!     .collect();
//! let mut a = Analyzer::new(sr, 1)?;
//! for chunk in x.chunks(65_536) {
//!     a.push(chunk)?;
//! }
//! let result = a.finish()?;
//! assert_eq!(result.peaks.values.len(), 3 * 800); // 100 points a second, three bands each
//! assert_eq!(result.fingerprint.len(), 16);
//!
//! // A grid at 120 bpm with a bar starting at 0.25 s, halved: every second beat is kept.
//! let g = Grid::new(0.25, 120.0, 0)?.halved()?;
//! assert_eq!(g.bpm(), 60.0);
//! assert_eq!(g.beat_time(1.0), 1.25);
//! # Ok::<(), track_analysis::TrackError>(())
//! ```

use std::fmt;

mod analyzer;
mod fingerprint;
mod grid;
mod key;
mod mono;
mod peaks;
mod tempo;

pub use analyzer::{Analysis, Analyzer, analyze};
pub use fingerprint::{Fingerprinter, fingerprint};
pub use grid::{BEATS_PER_BAR, Grid, MAX_GRID_BPM, MAX_SECONDS, MIN_TAPS};
pub use key::{KEY_CONFIDENCE_MIN, Key, analyze_key, key_name};
pub use mono::mono_mix;
pub use peaks::{POINTS_PER_SECOND, PeakMeter, Peaks, band_peaks};
pub use tempo::{
    Alternative, Correction, MAX_BPM, MIN_BPM, TEMPO_RATIOS, Tempo, analyze_tempo,
    tempo_alternatives,
};

/// An argument outside the range a function accepts, or audio the analyser refused.
#[derive(Debug, Clone, PartialEq)]
pub enum TrackError {
    /// An argument (or a buffer) outside the range the function accepts.
    Invalid {
        /// The parameter that was out of range.
        name: &'static str,
        /// The offending value (for a length, the number as an `f64`), when there is one.
        value: Option<f64>,
        /// What the parameter must be.
        requirement: &'static str,
    },
    /// stratum-dsp refused the audio (its message), for example audio that is all silence.
    Analyser(String),
}

impl fmt::Display for TrackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid {
                name,
                value,
                requirement,
            } => {
                write!(f, "{name} must be {requirement}")?;
                match value {
                    Some(v) => write!(f, ", got {v}"),
                    None => Ok(()),
                }
            }
            Self::Analyser(m) => write!(f, "the analyser refused the audio: {m}"),
        }
    }
}

impl std::error::Error for TrackError {}

impl From<mixing_core::MixError> for TrackError {
    fn from(e: mixing_core::MixError) -> Self {
        Self::Invalid {
            name: e.name(),
            value: e.value(),
            requirement: "accepted by mixing-core",
        }
    }
}

impl From<stratum_dsp::AnalysisError> for TrackError {
    fn from(e: stratum_dsp::AnalysisError) -> Self {
        Self::Analyser(e.to_string())
    }
}

/// The result type of this crate.
pub type Result<T> = std::result::Result<T, TrackError>;

fn require(ok: bool, name: &'static str, value: f64, requirement: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(TrackError::Invalid {
            name,
            value: Some(value),
            requirement,
        })
    }
}

/// A time in seconds that lies within [`MAX_SECONDS`] of the start (or of the beat it is
/// added to).
fn time_value(name: &'static str, x: f64) -> Result<f64> {
    require(
        x.is_finite() && x.abs() <= MAX_SECONDS,
        name,
        x,
        "a finite number of seconds, at most MAX_SECONDS (1e9) either way",
    )
    .map(|()| x)
}

/// A sample rate the analysis accepts (mixing-core's lowest, 8 kHz, and up).
fn sample_rate(sr: u32) -> Result<u32> {
    require(
        sr >= mixing_core::MIN_SR,
        "sr",
        f64::from(sr),
        "at least 8000 (mixing-core's MIN_SR)",
    )
    .map(|()| sr)
}

/// The number of frames in an interleaved buffer of `channels` channels (1 to mixing-core's
/// `MAX_CHANNELS`).
fn frames(len: usize, channels: usize) -> Result<usize> {
    require(
        (1..=mixing_core::MAX_CHANNELS).contains(&channels),
        "channels",
        channels as f64,
        "between 1 and 32 (mixing-core's MAX_CHANNELS)",
    )?;
    require(
        len.is_multiple_of(channels),
        "x",
        len as f64,
        "a whole number of frames long (a multiple of channels)",
    )
    .map(|()| len / channels)
}

/// Every sample finite: stratum-dsp rejects other values, and the fingerprint has no 16-bit
/// value for them.
fn finite_samples(x: &[f32]) -> Result<()> {
    match x.iter().position(|v| !v.is_finite()) {
        None => Ok(()),
        Some(i) => Err(TrackError::Invalid {
            name: "x",
            value: Some(f64::from(x[i])),
            requirement: "finite samples only",
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_name_the_parameter() {
        let e = frames(3, 2).unwrap_err();
        assert_eq!(
            e.to_string(),
            "x must be a whole number of frames long (a multiple of channels), got 3"
        );
        assert!(frames(4, 0).is_err() && frames(4, 33).is_err());
        assert!(sample_rate(7999).is_err() && sample_rate(8000).is_ok());
        assert!(finite_samples(&[0.0, f32::NAN]).is_err());
        assert!(finite_samples(&[0.0, f32::INFINITY]).is_err());
        assert!(time_value("t", 1e9).is_ok() && time_value("t", -1.5e9).is_err());
        let m: TrackError = mixing_core::Split::new(100, 1).unwrap_err().into();
        assert!(m.to_string().contains("mixing-core"), "{m}");
    }
}
