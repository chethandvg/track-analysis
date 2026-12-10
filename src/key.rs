// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! The key of a track, from stratum-dsp.

use crate::{Result, finite_samples, require, sample_rate};
use serde::Serialize;
use stratum_dsp::{AnalysisConfig, analyze_key as stratum_key};

/// Below this confidence an app should not show the key. Chosen on the rendered test set
/// only, where every track with harmony scored 0.50 or more and the drums-only track 0.09 at
/// 44.1 kHz (0.25 at 48 kHz). To be checked on real music.
pub const KEY_CONFIDENCE_MIN: f64 = 0.3;

/// Major keys by tonic, spelt with the fewest accidentals in the key signature.
const MAJOR_NAMES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];
/// Minor keys by tonic, spelt likewise.
const MINOR_NAMES: [&str; 12] = [
    "Cm", "C#m", "Dm", "Ebm", "Em", "Fm", "F#m", "Gm", "G#m", "Am", "Bbm", "Bm",
];

/// A key found in a track.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Key {
    /// The tonic as a pitch class: 0 is C, 1 is C♯ or D♭, … 11 is B.
    pub tonic: u32,
    /// True for a minor key.
    pub minor: bool,
    /// The short name, such as `Eb` or `F#m` ([`key_name`]).
    pub name: &'static str,
    /// stratum-dsp's confidence, 0 to 1; compare with [`KEY_CONFIDENCE_MIN`].
    pub confidence: f64,
    /// stratum-dsp's tonal clarity, 0 to 1.
    pub clarity: f64,
}

/// The short name of the key on `tonic` (0 = C … 11 = B): `C`, `Db`, … for major, `Cm`,
/// `C#m`, … for minor, with the spelling that has the fewest accidentals in its signature
/// (`F#` and `Ebm`, which have six either way, are spelt so).
pub fn key_name(tonic: u32, minor: bool) -> Result<&'static str> {
    require(
        tonic < 12,
        "tonic",
        f64::from(tonic),
        "a pitch class from 0 to 11",
    )?;
    let names = if minor { &MINOR_NAMES } else { &MAJOR_NAMES };
    Ok(names[tonic as usize])
}

/// The key of mono audio `mono` at `sr`, or `None` when stratum-dsp finds none.
pub fn analyze_key(mono: &[f32], sr: u32) -> Result<Option<Key>> {
    sample_rate(sr)?;
    finite_samples(mono)?;
    let k = stratum_key(mono, sr, &AnalysisConfig::default())?;
    let Some(found) = k.key else {
        return Ok(None);
    };
    let (tonic, minor) = match found {
        stratum_dsp::Key::Major(t) => (t, false),
        stratum_dsp::Key::Minor(t) => (t, true),
    };
    let tonic = tonic % 12;
    Ok(Some(Key {
        tonic,
        minor,
        name: key_name(tonic, minor)?,
        confidence: f64::from(k.key_confidence),
        clarity: f64::from(k.key_clarity),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(key_name(3, false).unwrap(), "Eb");
        assert_eq!(key_name(6, true).unwrap(), "F#m");
        assert_eq!(key_name(8, true).unwrap(), "G#m");
        assert_eq!(key_name(10, false).unwrap(), "Bb");
        assert!(key_name(12, false).is_err());
    }
}
