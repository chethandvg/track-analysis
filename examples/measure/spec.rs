// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! The test set: every track's tempo, first beat, key and style, the answers the analysers
//! are scored against.

use crate::key::Key;
use serde::{Deserialize, Serialize};

/// Length of every rendered track, seconds (leading silence included).
pub const DURATION_S: f64 = 90.0;
/// Sample rates the set is rendered at: 44.1 kHz, the CD rate and the rate stratum-dsp's README
/// says it is tuned at, and 48 kHz, a common output rate. A browser's `decodeAudioData`
/// resamples to its context's rate, which by default is the output device's preferred rate.
pub const RATES: [u32; 2] = [44_100, 48_000];
/// Every track is in 4/4.
pub const BEATS_PER_BAR: u32 = 4;

/// The drum part of a track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Drums {
    /// No drums.
    None,
    /// Kick on every beat, snare on 2 and 4, nothing else.
    Pulse,
    /// Backbeat: kick on 1, 3 and the "and" of 3, snare on 2 and 4, closed hats on eighths.
    Back,
    /// Two-step break: kick on 1 and the "and" of 3, snare on 2 and 4, closed hats on eighths.
    Break,
    /// Four to the floor: kick on every beat, clap on 2 and 4, open hats on the off-beats.
    Four,
}

/// The pitched part of a track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Harmony {
    /// No pitched sound.
    None,
    /// A pad holding each bar's chord, chord stabs on beats 1 and 3, bass on beats 1 and 3.
    Chords,
    /// The pad, a plucked arpeggio on every eighth (accented on the beat) and bass on beat 1.
    Arpeggio,
}

/// One track of the test set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    /// File stem, e.g. `t10_house_124_Am`.
    pub id: String,
    /// True tempo, beats per minute.
    pub bpm: f64,
    /// True first beat (beat 1 of bar 1), seconds from the start of the file.
    pub first_beat_s: f64,
    /// True key; `None` for a track with no pitched sound.
    pub key: Option<Key>,
    /// Drum part.
    pub drums: Drums,
    /// Pitched part.
    pub harmony: Harmony,
    /// Where the off-beat eighth falls inside the beat: 0.5 is straight, 2/3 is triplet swing.
    pub swing: f64,
    /// Closed hats on every sixteenth as well.
    pub hats16: bool,
    /// A brighter, louder bass whose harmonics blur the mode (a harder key test).
    pub bright_bass: bool,
    /// Bars at the start with only a quiet pad (no drums, no bass); the grid runs through them.
    pub quiet_intro_bars: u32,
    /// What the track tests.
    pub note: String,
}

impl Track {
    /// Seconds per beat.
    pub fn period_s(&self) -> f64 {
        60.0 / self.bpm
    }

    /// The true beat times inside the file, seconds.
    pub fn beats(&self, duration_s: f64) -> Vec<f64> {
        let p = self.period_s();
        (0..)
            .map(|k| self.first_beat_s + f64::from(k) * p)
            .take_while(|&t| t < duration_s)
            .collect()
    }

    /// The WAV file name for a sample rate, relative to the test-set folder.
    pub fn file(&self, sr: u32) -> String {
        format!("tracks/{sr}/{}.wav", self.id)
    }
}

/// One entry of `truth.json`: the track and the values derived from it, written out so that
/// the file can be read without this code.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    /// The track.
    #[serde(flatten)]
    pub track: Track,
    /// The key's name (`F#m`), or `null`.
    pub key_name: Option<String>,
    /// Seconds per beat.
    pub beat_period_s: f64,
    /// Seconds of the quiet intro.
    pub quiet_intro_s: f64,
    /// The WAV files, one per sample rate.
    pub files: Vec<String>,
}

/// The whole `truth.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Truth {
    /// What the file is.
    pub about: String,
    /// Length of every file, seconds.
    pub duration_s: f64,
    /// Sample rates rendered.
    pub sample_rates: Vec<u32>,
    /// Beats per bar of every track.
    pub beats_per_bar: u32,
    /// The tracks.
    pub tracks: Vec<Entry>,
}

impl Truth {
    /// The truth file for the given tracks.
    pub fn new(tracks: Vec<Track>) -> Self {
        let tracks = tracks
            .into_iter()
            .map(|t| Entry {
                key_name: t.key.map(Key::name),
                beat_period_s: t.period_s(),
                quiet_intro_s: f64::from(t.quiet_intro_bars * BEATS_PER_BAR) * t.period_s(),
                files: RATES.iter().map(|&sr| t.file(sr)).collect(),
                track: t,
            })
            .collect();
        Truth {
            about: "Rendered test tracks whose tempo, beat grid and key are known exactly. \
                    Beat k is at first_beat_s + k * beat_period_s. Keys: tonic as pitch class \
                    (C = 0), minor true or false."
                .into(),
            duration_s: DURATION_S,
            sample_rates: RATES.to_vec(),
            beats_per_bar: BEATS_PER_BAR,
            tracks,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn track(
    id: &str,
    bpm: f64,
    first_beat_s: f64,
    key: Option<Key>,
    drums: Drums,
    harmony: Harmony,
    swing: f64,
    note: &str,
) -> Track {
    Track {
        id: id.into(),
        bpm,
        first_beat_s,
        key,
        drums,
        harmony,
        swing,
        hats16: false,
        bright_bass: false,
        quiet_intro_bars: 0,
        note: note.into(),
    }
}

/// The test set: 19 tracks from 55 to 175 bpm, eight major and eight minor keys spread round
/// the circle of fifths, one drums-only track, and two harder key tests.
pub fn tracks() -> Vec<Track> {
    use Drums as D;
    use Harmony as H;
    let (maj, min) = (Key::major, Key::minor);
    let s = 0.5; // straight eighths
    let mut t = vec![
        track(
            "t01_slow_55_Eb",
            55.0,
            0.25,
            Some(maj(3)),
            D::Back,
            H::Chords,
            s,
            "under 60 bpm, hats on eighths",
        ),
        track(
            "t02_slow_58_F#m",
            58.0,
            0.6,
            Some(min(6)),
            D::Pulse,
            H::Chords,
            s,
            "under 60 bpm, kick and snare only",
        ),
        track(
            "t03_hiphop_70_Bm",
            70.0,
            0.1,
            Some(min(11)),
            D::Back,
            H::Chords,
            s,
            "slow backbeat",
        ),
        track(
            "t04_harmony_80_E",
            80.0,
            0.5,
            Some(maj(4)),
            D::None,
            H::Arpeggio,
            s,
            "harmony only, no drums",
        ),
        track(
            "t05_boombap_88_Cm",
            88.0,
            0.35,
            Some(min(0)),
            D::Back,
            H::Chords,
            0.58,
            "light swing (0.58)",
        ),
        track(
            "t06_swing_96_G",
            96.0,
            0.333,
            Some(maj(7)),
            D::Back,
            H::Chords,
            2.0 / 3.0,
            "triplet swing on the eighths",
        ),
        track(
            "t07_drums_100",
            100.0,
            0.15,
            None,
            D::Break,
            H::None,
            s,
            "drums only, no key",
        ),
        track(
            "t08_frac_105.5_Dm",
            105.5,
            0.42,
            Some(min(2)),
            D::Four,
            H::Chords,
            s,
            "tempo not a whole number",
        ),
        track(
            "t09_intro_120_Bb",
            120.0,
            0.2,
            Some(maj(10)),
            D::Four,
            H::Chords,
            s,
            "quiet intro: 8 bars of soft pad only",
        ),
        track(
            "t10_house_124_Am",
            124.0,
            0.37,
            Some(min(9)),
            D::Four,
            H::Chords,
            s,
            "plain house",
        ),
        track(
            "t11_silence_128_C",
            128.0,
            1.234,
            Some(maj(0)),
            D::Four,
            H::Chords,
            s,
            "1.234 s of silence first",
        ),
        track(
            "t12_techno_132_Gm",
            132.0,
            0.05,
            Some(min(7)),
            D::Four,
            H::Chords,
            s,
            "sixteenth hats",
        ),
        track(
            "t13_trance_140_F#",
            140.0,
            0.2,
            Some(maj(6)),
            D::Four,
            H::Chords,
            s,
            "six sharps",
        ),
        track(
            "t14_back_150_G#m",
            150.0,
            0.3,
            Some(min(8)),
            D::Back,
            H::Chords,
            s,
            "fast backbeat",
        ),
        track(
            "t15_fast_165_B",
            165.0,
            0.15,
            Some(maj(11)),
            D::Four,
            H::Chords,
            s,
            "over 160 bpm",
        ),
        track(
            "t16_dnb_174_Fm",
            174.0,
            0.08,
            Some(min(5)),
            D::Break,
            H::Chords,
            s,
            "drum and bass break",
        ),
        track(
            "t17_top_175_Db",
            175.0,
            0.4,
            Some(maj(1)),
            D::Four,
            H::Chords,
            s,
            "175 bpm, five flats",
        ),
    ];
    t[8].quiet_intro_bars = 8;
    t[11].hats16 = true;
    // The same two tracks again with the bright bass: harder key tests.
    for (src, id) in [
        (7, "t18_brightbass_105.5_Dm"),
        (15, "t19_brightbass_174_Fm"),
    ] {
        let mut v = t[src].clone();
        v.id = id.into();
        v.bright_bass = true;
        v.note = format!("{}; bright bass that blurs the mode", v.note);
        t.push(v);
    }
    t
}
