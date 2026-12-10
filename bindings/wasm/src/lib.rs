// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! WebAssembly bindings for `track-analysis`. Every function keeps the Rust name, so the
//! golden vectors can call it by name; invalid input throws a JS `Error`. Samples cross the
//! boundary as `Float32Array` (plain arrays of numbers are accepted too), interleaved with
//! the channel count as an argument. Results are plain objects and arrays, with sample-like
//! data (the mono mix, the peaks) as `Float32Array`. Channel counts, sample rates and other
//! whole numbers are ordinary JS numbers that must be whole, so JavaScript never sees a
//! `BigInt`. A grid is passed as its three numbers `first_beat, bpm, bar_beat` and comes back
//! as an object of them. For a whole track in a Web Worker, see `worker.mjs`.

use js_sys::{Float32Array, Reflect};
use serde::Serialize;
use track_analysis_rs as imp;
use wasm_bindgen::prelude::*;

/// The largest whole number a JS number holds exactly, 2⁵³ − 1.
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// `x` as a whole number of type `T`, or an error naming the parameter.
fn whole<T: TryFrom<u64>>(name: &str, x: f64) -> Result<T, JsError> {
    if (0.0..=MAX_SAFE_INTEGER).contains(&x)
        && x.fract() == 0.0
        && let Ok(v) = T::try_from(x as u64)
    {
        return Ok(v);
    }
    Err(JsError::new(&format!(
        "{name} must be a whole number in range, got {x}"
    )))
}

/// `x` as a whole number that may be negative.
fn int(name: &str, x: f64) -> Result<i64, JsError> {
    if x.abs() <= MAX_SAFE_INTEGER && x.fract() == 0.0 {
        return Ok(x as i64);
    }
    Err(JsError::new(&format!(
        "{name} must be a whole number in range, got {x}"
    )))
}

/// A record as a plain JS object (`null` for `None`).
fn js<T: Serialize>(v: &T) -> Result<JsValue, JsError> {
    v.serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|e| JsError::new(&e.to_string()))
}

/// Sets `obj.values` to the peak values as a `Float32Array`.
fn set_values(obj: &JsValue, values: &[f32]) -> Result<(), JsError> {
    Reflect::set(obj, &"values".into(), &Float32Array::from(values))
        .map(|_| ())
        .map_err(|_| JsError::new("could not set values"))
}

/// Peaks as an object whose `values` are a `Float32Array`.
fn peaks_js(mut p: imp::Peaks) -> Result<JsValue, JsError> {
    let values = std::mem::take(&mut p.values);
    let o = js(&p)?;
    set_values(&o, &values)?;
    Ok(o)
}

/// A whole analysis as an object, its peak values as in [`peaks_js`].
fn analysis_js(mut a: imp::Analysis) -> Result<JsValue, JsError> {
    let values = std::mem::take(&mut a.peaks.values);
    let o = js(&a)?;
    let peaks =
        Reflect::get(&o, &"peaks".into()).map_err(|_| JsError::new("could not read peaks"))?;
    set_values(&peaks, &values)?;
    Ok(o)
}

fn grid(first_beat: f64, bpm: f64, bar_beat: f64) -> Result<imp::Grid, JsError> {
    Ok(imp::Grid::new(first_beat, bpm, int("bar_beat", bar_beat)?)?)
}

/// The crate version.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

/// The mono mix of `x`: the mean of each frame's channels, in 32-bit floats.
#[wasm_bindgen]
pub fn mono_mix(x: &[f32], channels: f64) -> Result<Vec<f32>, JsError> {
    Ok(imp::mono_mix(x, whole("channels", channels)?)?)
}

/// Peaks per band (low, mid, high) of `x`'s mono mix, `points_per_second` points a second.
#[wasm_bindgen]
pub fn band_peaks(
    x: &[f32],
    channels: f64,
    sr: f64,
    points_per_second: f64,
) -> Result<JsValue, JsError> {
    peaks_js(imp::band_peaks(
        x,
        whole("channels", channels)?,
        whole("sr", sr)?,
        points_per_second,
    )?)
}

/// The fingerprint of `x`: 16 lower-case hexadecimal digits.
#[wasm_bindgen]
pub fn fingerprint(x: &[f32], channels: f64, sr: f64) -> Result<String, JsError> {
    Ok(imp::fingerprint(
        x,
        whole("channels", channels)?,
        whole("sr", sr)?,
    )?)
}

/// The related tempos of `bpm`, as objects `{bpm, num, den}`.
#[wasm_bindgen]
pub fn tempo_alternatives(bpm: f64) -> Result<JsValue, JsError> {
    js(&imp::tempo_alternatives(bpm)?)
}

/// The grid with a beat at `beat_s` on which beat `bar_beat` (counted from it) starts a bar.
#[wasm_bindgen]
pub fn grid_new(beat_s: f64, bpm: f64, bar_beat: f64) -> Result<JsValue, JsError> {
    js(&grid(beat_s, bpm, bar_beat)?)
}

/// The grid with every beat moved by `seconds`.
#[wasm_bindgen]
pub fn grid_shift(
    first_beat: f64,
    bpm: f64,
    bar_beat: f64,
    seconds: f64,
) -> Result<JsValue, JsError> {
    js(&grid(first_beat, bpm, bar_beat)?.shifted(seconds)?)
}

/// The grid at `num / den` times the tempo through beat `beat` of the grid, counted from its
/// first bar start (0 when left out: the bar start is kept).
#[wasm_bindgen]
pub fn grid_scale(
    first_beat: f64,
    bpm: f64,
    bar_beat: f64,
    num: f64,
    den: f64,
    beat: Option<f64>,
) -> Result<JsValue, JsError> {
    let g = grid(first_beat, bpm, bar_beat)?;
    let beat = int("beat", beat.unwrap_or(0.0))?;
    js(&g.scaled_at(whole("num", num)?, whole("den", den)?, beat)?)
}

/// The grid with the beat nearest to `t` starting a bar.
#[wasm_bindgen]
pub fn grid_bar_start_at(
    first_beat: f64,
    bpm: f64,
    bar_beat: f64,
    t: f64,
) -> Result<JsValue, JsError> {
    js(&grid(first_beat, bpm, bar_beat)?.with_bar_start_at(t)?)
}

/// The grid fitted to tap times (seconds, rising), the first tap starting a bar.
#[wasm_bindgen]
pub fn grid_from_taps(taps: &[f64]) -> Result<JsValue, JsError> {
    js(&imp::Grid::from_taps(taps)?)
}

/// The short name of the key on `tonic` (0 = C … 11 = B), major or minor.
#[wasm_bindgen]
pub fn key_name(tonic: f64, minor: bool) -> Result<String, JsError> {
    Ok(imp::key_name(whole("tonic", tonic)?, minor)?.to_owned())
}

/// The tempo, grid and alternatives of mono audio at `sr`, or `null`.
#[wasm_bindgen]
pub fn analyze_tempo(mono: &[f32], sr: f64) -> Result<JsValue, JsError> {
    js(&imp::analyze_tempo(mono, whole("sr", sr)?)?)
}

/// The key of mono audio at `sr`, or `null`.
#[wasm_bindgen]
pub fn analyze_key(mono: &[f32], sr: f64) -> Result<JsValue, JsError> {
    js(&imp::analyze_key(mono, whole("sr", sr)?)?)
}

/// Everything about the interleaved buffer `x`: fingerprint, peaks, tempo, key.
#[wasm_bindgen]
pub fn analyze(x: &[f32], channels: f64, sr: f64) -> Result<JsValue, JsError> {
    analysis_js(imp::analyze(
        x,
        whole("channels", channels)?,
        whole("sr", sr)?,
    )?)
}

/// An analysis fed in chunks: `push(chunk)` in order, then `finish()` once, then `free()`.
#[wasm_bindgen]
pub struct Analyzer {
    inner: Option<imp::Analyzer>,
}

#[wasm_bindgen]
impl Analyzer {
    /// An analysis of `channels` interleaved channels at `sr`, with `points_per_second`
    /// waveform points a second (100 when left out), and the tempo and the key found on the
    /// first `max_seconds` of the track only (the whole track when left out), which bounds
    /// their memory.
    #[wasm_bindgen(constructor)]
    pub fn new(
        sr: f64,
        channels: f64,
        points_per_second: Option<f64>,
        max_seconds: Option<f64>,
    ) -> Result<Analyzer, JsError> {
        let a = imp::Analyzer::with_points_per_second(
            whole("sr", sr)?,
            whole("channels", channels)?,
            points_per_second.unwrap_or(imp::POINTS_PER_SECOND),
        )?;
        let a = match max_seconds {
            Some(s) => a.with_max_seconds(s)?,
            None => a,
        };
        Ok(Self { inner: Some(a) })
    }

    fn live(&mut self) -> Result<&mut imp::Analyzer, JsError> {
        self.inner
            .as_mut()
            .ok_or_else(|| JsError::new("this Analyzer has finished"))
    }

    /// Room for `frames` more frames (pass the track's length when it is known).
    pub fn reserve(&mut self, frames: f64) -> Result<(), JsError> {
        let n = whole("frames", frames)?;
        self.live()?.reserve(n);
        Ok(())
    }

    /// The number of frames pushed so far.
    #[wasm_bindgen(getter)]
    pub fn frames(&self) -> f64 {
        self.inner.as_ref().map_or(0.0, |a| a.frames() as f64)
    }

    /// Adds interleaved samples (whole frames, finite values).
    pub fn push(&mut self, x: &[f32]) -> Result<(), JsError> {
        Ok(self.live()?.push(x)?)
    }

    /// The analysis of everything pushed. The Analyzer cannot be used after it.
    pub fn finish(&mut self) -> Result<JsValue, JsError> {
        self.live()?;
        let a = self.inner.take().expect("checked above");
        analysis_js(a.finish()?)
    }
}
