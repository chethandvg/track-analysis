// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Renders a [`Track`] to mono samples with the released `signal-core`, `synthesis-theory`
//! and `pitch-math` crates. Every hit and note starts on its exact time (to the nearest
//! sample), so the beat grid and key of `spec` are the answers.

use crate::Result;
use crate::spec::{BEATS_PER_BAR, DURATION_S, Drums, Harmony, Track};
use pitch_math::midi_to_hz;
use signal_core::{exp_decay, highpass, mix_into, n_samples, osc, osc_sweep, white_noise};
use std::collections::HashMap;
use synthesis_theory::{karplus_strong_tuned, soft_voice};

/// Peak level of a finished track.
const PEAK: f64 = 0.89;
/// Pad level in the quiet intro, against 1.0 in the body of the track.
const INTRO_PAD: f64 = 0.25;
/// Bass: (low-pass of the pluck's burst in Hz, level). The usual bass is a dark plucked
/// string. The bright one, louder and with more of its 5th harmonic (a major third above the
/// root), makes the mode harder to hear; two tracks use it on purpose.
const BASS: (f64, f64) = (350.0, 0.35);
const BRIGHT_BASS: (f64, f64) = (900.0, 0.5);

/// The drum sounds, rendered once per sample rate.
struct Kit {
    kick: Vec<f64>,
    snare: Vec<f64>,
    clap: Vec<f64>,
    hat: Vec<f64>,
    open_hat: Vec<f64>,
}

/// A noise burst high-passed at `cutoff_hz` that falls 60 dB in `t60` seconds.
fn noise_hit(dur: f64, cutoff_hz: f64, t60: f64, seed: u64, sr: u32) -> Result<Vec<f64>> {
    let n = n_samples(dur, sr)?;
    let noise = highpass(&white_noise(n, seed)?, 1, cutoff_hz, sr)?;
    Ok(scaled(noise, &exp_decay(n, t60, sr)?, 1.0))
}

/// `x` times `env` times `gain`, sample by sample.
fn scaled(x: Vec<f64>, env: &[f64], gain: f64) -> Vec<f64> {
    x.into_iter().zip(env).map(|(a, e)| a * e * gain).collect()
}

impl Kit {
    fn new(sr: u32) -> Result<Self> {
        let rate = f64::from(sr);
        let n = n_samples(0.3, sr)?;
        // Kick: a sine gliding from 150 Hz down to 50 Hz.
        let glide: Vec<f64> = (0..n)
            .map(|i| 50.0 + 100.0 * (-(i as f64) / rate / 0.03).exp())
            .collect();
        let kick = scaled(osc_sweep(&glide, sr, 0.0)?, &exp_decay(n, 0.35, sr)?, 1.0);
        // Snare: bright noise plus a 185 Hz body.
        let mut snare = noise_hit(0.25, 1500.0, 0.2, 11, sr)?;
        let body = osc(185.0, 0.25, sr, 0.0)?;
        let body_env = exp_decay(body.len(), 0.12, sr)?;
        snare
            .iter_mut()
            .zip(scaled(body, &body_env, 0.6))
            .for_each(|(s, b)| *s += b);
        Ok(Kit {
            kick,
            snare,
            clap: noise_hit(0.2, 1000.0, 0.15, 12, sr)?,
            hat: noise_hit(0.06, 7000.0, 0.05, 13, sr)?,
            open_hat: noise_hit(0.3, 7000.0, 0.25, 14, sr)?,
        })
    }

    /// The hits of one bar: (place in beats, sound, gain).
    fn pattern(&self, drums: Drums, hats16: bool) -> Vec<(f64, &[f64], f64)> {
        let (k, s, c) = (&self.kick[..], &self.snare[..], &self.clap[..]);
        let (h, o) = (&self.hat[..], &self.open_hat[..]);
        let eighths = |gain: f64| (0..8).map(move |i| (i as f64 * 0.5, h, gain));
        let mut hits: Vec<(f64, &[f64], f64)> = match drums {
            Drums::None => vec![],
            Drums::Pulse => vec![
                (0.0, k, 1.0),
                (1.0, k, 1.0),
                (2.0, k, 1.0),
                (3.0, k, 1.0),
                (1.0, s, 0.6),
                (3.0, s, 0.6),
            ],
            Drums::Back => [
                (0.0, k, 1.0),
                (2.0, k, 1.0),
                (2.5, k, 0.7),
                (1.0, s, 0.7),
                (3.0, s, 0.7),
            ]
            .into_iter()
            .chain(eighths(0.18))
            .collect(),
            Drums::Break => [(0.0, k, 1.0), (2.5, k, 0.9), (1.0, s, 0.8), (3.0, s, 0.8)]
                .into_iter()
                .chain(eighths(0.16))
                .collect(),
            Drums::Four => (0..4)
                .flat_map(|b| {
                    let b = f64::from(b);
                    [(b, k, 1.0), (b + 0.5, o, 0.2)]
                })
                .chain([(1.0, c, 0.55), (3.0, c, 0.55)])
                .collect(),
        };
        if hats16 {
            hits.extend((0..16).map(|i| (i as f64 * 0.25, h, 0.08)));
        }
        hits
    }
}

/// Notes rendered once per track and reused: (sound, MIDI note) to samples.
struct Notes {
    sr: u32,
    bar_s: f64,
    bass_hz: f64,
    cache: HashMap<(Sound, i32), Vec<f64>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Sound {
    Pad,
    Pluck,
    Bass,
}

impl Notes {
    fn get(&mut self, sound: Sound, midi: i32) -> Result<&[f64]> {
        if !self.cache.contains_key(&(sound, midi)) {
            let f = midi_to_hz(f64::from(midi))?;
            let sr = self.sr;
            let x = match sound {
                Sound::Pad => soft_voice(f, self.bar_s, sr, 5.0, 6.0)?,
                Sound::Pluck => karplus_strong_tuned(f, 1.5, sr, 0.996, midi as u64, Some(2500.0))?,
                Sound::Bass => {
                    karplus_strong_tuned(f, 1.2, sr, 0.994, midi as u64, Some(self.bass_hz))?
                }
            };
            self.cache.insert((sound, midi), x);
        }
        Ok(&self.cache[&(sound, midi)])
    }
}

/// The chord of bar `bar`: (root pitch class offset from the tonic, triad intervals).
/// Major keys run I-IV-V-I; minor keys i-iv-V-i with the harmonic-minor V (raised seventh),
/// so the mode is clear.
fn chord(minor: bool, bar: u32) -> (i32, [i32; 3]) {
    const MAJ: [i32; 3] = [0, 4, 7];
    const MIN: [i32; 3] = [0, 3, 7];
    let tonic = if minor { MIN } else { MAJ };
    match bar % 4 {
        1 => (5, tonic),
        2 => (7, MAJ),
        _ => (0, tonic),
    }
}

/// Renders `track` at `sr`: mono samples, peak [`PEAK`], [`DURATION_S`] long.
pub fn render(track: &Track, sr: u32) -> Result<Vec<f64>> {
    let mut buf = vec![0.0; n_samples(DURATION_S, sr)?];
    let beat = track.period_s();
    let bar_s = f64::from(BEATS_PER_BAR) * beat;
    let kit = Kit::new(sr)?;
    let hits = kit.pattern(track.drums, track.hats16);
    let (bass_hz, bass_gain) = if track.bright_bass { BRIGHT_BASS } else { BASS };
    let mut notes = Notes {
        sr,
        bar_s,
        bass_hz,
        cache: HashMap::new(),
    };
    let swing = |p: f64| {
        if (p.fract() - 0.5).abs() < 1e-9 {
            p.floor() + track.swing
        } else {
            p
        }
    };
    let bars = ((DURATION_S - track.first_beat_s) / bar_s).ceil() as u32;
    for bar in 0..bars {
        let start = track.first_beat_s + f64::from(bar) * bar_s;
        let at = |p: f64| start + swing(p) * beat;
        let intro = bar < track.quiet_intro_bars;
        if !intro {
            for &(p, sound, gain) in &hits {
                mix_into(&mut buf, sound, 1, at(p), gain, sr)?;
            }
        }
        let Some(key) = track.key.filter(|_| track.harmony != Harmony::None) else {
            continue;
        };
        let (degree, triad) = chord(key.minor, bar);
        let root = 48 + (i32::from(key.tonic) + degree) % 12; // C3 to B3
        let tones = [root + triad[0], root + triad[1], root + triad[2], root + 12];
        let pad = if intro { 0.10 * INTRO_PAD } else { 0.10 };
        for &m in &tones {
            mix_into(&mut buf, notes.get(Sound::Pad, m)?, 1, start, pad, sr)?;
        }
        if intro {
            continue;
        }
        let bass = root - 12;
        match track.harmony {
            Harmony::Chords => {
                for p in [0.0, 2.0] {
                    for &m in &tones[..3] {
                        mix_into(
                            &mut buf,
                            notes.get(Sound::Pluck, m + 12)?,
                            1,
                            at(p),
                            0.12,
                            sr,
                        )?;
                    }
                    mix_into(
                        &mut buf,
                        notes.get(Sound::Bass, bass)?,
                        1,
                        at(p),
                        bass_gain,
                        sr,
                    )?;
                }
            }
            Harmony::Arpeggio => {
                let order = [0, 1, 2, 3, 2, 1, 0, 1];
                for (i, &o) in order.iter().enumerate() {
                    let p = i as f64 * 0.5;
                    let gain = if i % 2 == 0 { 0.35 } else { 0.2 };
                    mix_into(
                        &mut buf,
                        notes.get(Sound::Pluck, tones[o] + 12)?,
                        1,
                        at(p),
                        gain,
                        sr,
                    )?;
                }
                mix_into(
                    &mut buf,
                    notes.get(Sound::Bass, bass)?,
                    1,
                    start,
                    bass_gain,
                    sr,
                )?;
            }
            Harmony::None => {}
        }
    }
    let peak = buf.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    if peak > 0.0 {
        buf.iter_mut().for_each(|x| *x *= PEAK / peak);
    }
    Ok(buf)
}
