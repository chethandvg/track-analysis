// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Musical keys and how an estimate relates to the true key.

use serde::{Deserialize, Serialize};

/// A key: its tonic as a pitch class (C = 0, C#/Db = 1, ..., B = 11) and its mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    /// Pitch class of the tonic, 0 to 11.
    pub tonic: u8,
    /// True for minor, false for major.
    pub minor: bool,
}

impl Key {
    /// The major key on `tonic`.
    pub const fn major(tonic: u8) -> Self {
        Key {
            tonic: tonic % 12,
            minor: false,
        }
    }

    /// The minor key on `tonic`.
    pub const fn minor(tonic: u8) -> Self {
        Key {
            tonic: tonic % 12,
            minor: true,
        }
    }

    /// The key from a tonic of any integer type and a mode flag.
    pub fn from_parts(tonic: i64, minor: bool) -> Self {
        Key {
            tonic: tonic.rem_euclid(12) as u8,
            minor,
        }
    }

    /// The usual short name, from the library: `Eb`, `F#m`.
    pub fn name(self) -> String {
        track_analysis::key_name(u32::from(self.tonic), self.minor)
            .expect("a pitch class from 0 to 11")
            .to_string()
    }

    /// Pitch class of the major key with the same key signature.
    pub fn relative_major(self) -> u8 {
        if self.minor {
            (self.tonic + 3) % 12
        } else {
            self.tonic
        }
    }
}

/// How an estimated key relates to the true one (the MIREX categories).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Relation {
    /// The same key.
    Exact,
    /// Same mode, tonic a fifth above or below.
    Fifth,
    /// The other mode with the same key signature (C and Am).
    Relative,
    /// The other mode on the same tonic (C and Cm).
    Parallel,
    /// Anything else, or no key at all.
    Wrong,
}

impl Relation {
    /// The relation of `est` to `truth`; `None` (no key reported) counts as wrong.
    pub fn of(truth: Key, est: Option<Key>) -> Self {
        let Some(est) = est else {
            return Relation::Wrong;
        };
        let up = (est.tonic + 12 - truth.tonic) % 12;
        let same_mode = est.minor == truth.minor;
        if est == truth {
            Relation::Exact
        } else if same_mode && (up == 7 || up == 5) {
            Relation::Fifth
        } else if !same_mode && est.relative_major() == truth.relative_major() {
            Relation::Relative
        } else if !same_mode && est.tonic == truth.tonic {
            Relation::Parallel
        } else {
            Relation::Wrong
        }
    }

    /// The MIREX weighted score: 1, 0.5, 0.3, 0.2 or 0.
    pub fn weight(self) -> f64 {
        match self {
            Relation::Exact => 1.0,
            Relation::Fifth => 0.5,
            Relation::Relative => 0.3,
            Relation::Parallel => 0.2,
            Relation::Wrong => 0.0,
        }
    }

    /// Lower-case label for tables.
    pub fn label(self) -> &'static str {
        match self {
            Relation::Exact => "exact",
            Relation::Fifth => "fifth",
            Relation::Relative => "relative",
            Relation::Parallel => "parallel",
            Relation::Wrong => "wrong",
        }
    }
}
