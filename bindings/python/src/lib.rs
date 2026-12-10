// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Python bindings for `track-analysis`. Every function keeps the Rust name and argument
//! order, so the golden vectors can call it by name. Samples are accepted as numpy arrays or
//! any sequence of numbers (interleaved, with the channel count as an argument; float32 is
//! used as it is, other types are converted). Results are dicts and lists, with sample-like
//! data (the mono mix, the peaks) as float32 numpy arrays. Invalid input raises `ValueError`
//! (`OverflowError` for a negative or too-large integer argument, `TypeError` for a
//! non-integer one). A grid is passed as its three numbers `first_beat, bpm, bar_beat` and
//! comes back as a dict of them.

use pyo3::prelude::*;

#[pymodule]
mod track_analysis {
    use numpy::{AllowTypeChange, IntoPyArray, PyArray1, PyArrayLike1};
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;
    use serde::Serialize;
    use std::borrow::Cow;
    use track_analysis_rs as imp;

    /// A samples argument: a float32 numpy array, or anything numpy can convert to one.
    type Samples<'py> = PyArrayLike1<'py, f32, AllowTypeChange>;

    fn ok<T>(r: imp::Result<T>) -> PyResult<T> {
        r.map_err(|e| PyValueError::new_err(e.to_string()))
    }

    /// The elements of `x`, borrowed when the array is contiguous.
    fn slice<'a>(x: &'a Samples<'_>) -> Cow<'a, [f32]> {
        x.as_slice()
            .map_or_else(|_| Cow::Owned(x.as_array().to_vec()), Cow::Borrowed)
    }

    /// A record as a dict (or `None`), through its serde form.
    fn record<'py, T: Serialize>(py: Python<'py>, v: &T) -> PyResult<Bound<'py, PyAny>> {
        Ok(pythonize::pythonize(py, v)?)
    }

    /// Peaks as a dict whose `values` are a float32 numpy array (moved, not copied element by
    /// element into a list).
    fn peaks_dict<'py>(py: Python<'py>, mut p: imp::Peaks) -> PyResult<Bound<'py, PyAny>> {
        let values = std::mem::take(&mut p.values);
        let d = record(py, &p)?;
        d.set_item("values", values.into_pyarray(py))?;
        Ok(d)
    }

    /// A whole analysis as a dict, its peak values as in [`peaks_dict`].
    fn analysis_dict<'py>(py: Python<'py>, mut a: imp::Analysis) -> PyResult<Bound<'py, PyAny>> {
        let values = std::mem::take(&mut a.peaks.values);
        let d = record(py, &a)?;
        d.get_item("peaks")?
            .set_item("values", values.into_pyarray(py))?;
        Ok(d)
    }

    fn grid(first_beat: f64, bpm: f64, bar_beat: i64) -> PyResult<imp::Grid> {
        ok(imp::Grid::new(first_beat, bpm, bar_beat))
    }

    #[pymodule_init]
    fn init(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add("__version__", env!("CARGO_PKG_VERSION"))?;
        m.add("POINTS_PER_SECOND", imp::POINTS_PER_SECOND)?;
        m.add("BEATS_PER_BAR", imp::BEATS_PER_BAR)?;
        m.add("MAX_GRID_BPM", imp::MAX_GRID_BPM)?;
        m.add("MAX_SECONDS", imp::MAX_SECONDS)?;
        m.add("MIN_TAPS", imp::MIN_TAPS)?;
        m.add("MIN_BPM", imp::MIN_BPM)?;
        m.add("MAX_BPM", imp::MAX_BPM)?;
        m.add("TEMPO_RATIOS", imp::TEMPO_RATIOS.to_vec())?;
        m.add("KEY_CONFIDENCE_MIN", imp::KEY_CONFIDENCE_MIN)
    }

    /// The mono mix of x: the mean of each frame's channels, in float32.
    #[pyfunction]
    fn mono_mix<'py>(
        py: Python<'py>,
        x: Samples<'py>,
        channels: usize,
    ) -> PyResult<Bound<'py, PyArray1<f32>>> {
        Ok(ok(imp::mono_mix(&slice(&x), channels))?.into_pyarray(py))
    }

    /// Peaks per band (low, mid, high) of x's mono mix, points_per_second points a second.
    #[pyfunction]
    fn band_peaks<'py>(
        py: Python<'py>,
        x: Samples<'py>,
        channels: usize,
        sr: u32,
        points_per_second: f64,
    ) -> PyResult<Bound<'py, PyAny>> {
        let p = ok(imp::band_peaks(&slice(&x), channels, sr, points_per_second))?;
        peaks_dict(py, p)
    }

    /// The fingerprint of x: 16 lower-case hexadecimal digits.
    #[pyfunction]
    fn fingerprint(x: Samples<'_>, channels: usize, sr: u32) -> PyResult<String> {
        ok(imp::fingerprint(&slice(&x), channels, sr))
    }

    /// The related tempos of bpm, as dicts {bpm, num, den}.
    #[pyfunction]
    fn tempo_alternatives(py: Python<'_>, bpm: f64) -> PyResult<Bound<'_, PyAny>> {
        record(py, &ok(imp::tempo_alternatives(bpm))?)
    }

    /// The grid with a beat at beat_s on which beat bar_beat (counted from it) starts a bar.
    #[pyfunction]
    fn grid_new(
        py: Python<'_>,
        beat_s: f64,
        bpm: f64,
        bar_beat: i64,
    ) -> PyResult<Bound<'_, PyAny>> {
        record(py, &grid(beat_s, bpm, bar_beat)?)
    }

    /// The grid with every beat moved by seconds.
    #[pyfunction]
    fn grid_shift(
        py: Python<'_>,
        first_beat: f64,
        bpm: f64,
        bar_beat: i64,
        seconds: f64,
    ) -> PyResult<Bound<'_, PyAny>> {
        record(py, &ok(grid(first_beat, bpm, bar_beat)?.shifted(seconds))?)
    }

    /// The grid at num/den times the tempo through beat `beat` of the grid, counted from its
    /// first bar start (0, the default, keeps the bar start).
    #[pyfunction]
    #[pyo3(signature = (first_beat, bpm, bar_beat, num, den, beat = 0))]
    fn grid_scale(
        py: Python<'_>,
        first_beat: f64,
        bpm: f64,
        bar_beat: i64,
        num: u32,
        den: u32,
        beat: i64,
    ) -> PyResult<Bound<'_, PyAny>> {
        record(
            py,
            &ok(grid(first_beat, bpm, bar_beat)?.scaled_at(num, den, beat))?,
        )
    }

    /// The grid with the beat nearest to t starting a bar.
    #[pyfunction]
    fn grid_bar_start_at(
        py: Python<'_>,
        first_beat: f64,
        bpm: f64,
        bar_beat: i64,
        t: f64,
    ) -> PyResult<Bound<'_, PyAny>> {
        record(
            py,
            &ok(grid(first_beat, bpm, bar_beat)?.with_bar_start_at(t))?,
        )
    }

    /// The grid fitted to tap times (seconds, rising), the first tap starting a bar.
    #[pyfunction]
    fn grid_from_taps(py: Python<'_>, taps: Vec<f64>) -> PyResult<Bound<'_, PyAny>> {
        record(py, &ok(imp::Grid::from_taps(&taps))?)
    }

    /// The short name of the key on tonic (0 = C ... 11 = B), major or minor.
    #[pyfunction]
    fn key_name(tonic: u32, minor: bool) -> PyResult<&'static str> {
        ok(imp::key_name(tonic, minor))
    }

    /// The tempo, grid and alternatives of mono audio at sr, or None.
    #[pyfunction]
    fn analyze_tempo<'py>(
        py: Python<'py>,
        mono: Samples<'py>,
        sr: u32,
    ) -> PyResult<Bound<'py, PyAny>> {
        record(py, &ok(imp::analyze_tempo(&slice(&mono), sr))?)
    }

    /// The key of mono audio at sr, or None.
    #[pyfunction]
    fn analyze_key<'py>(
        py: Python<'py>,
        mono: Samples<'py>,
        sr: u32,
    ) -> PyResult<Bound<'py, PyAny>> {
        record(py, &ok(imp::analyze_key(&slice(&mono), sr))?)
    }

    /// Everything about the interleaved buffer x: fingerprint, peaks, tempo, key.
    #[pyfunction]
    fn analyze<'py>(
        py: Python<'py>,
        x: Samples<'py>,
        channels: usize,
        sr: u32,
    ) -> PyResult<Bound<'py, PyAny>> {
        analysis_dict(py, ok(imp::analyze(&slice(&x), channels, sr))?)
    }

    /// An analysis fed in chunks: push(chunk) in order, then finish() once.
    #[pyclass]
    struct Analyzer {
        inner: Option<imp::Analyzer>,
    }

    impl Analyzer {
        fn live(&mut self) -> PyResult<&mut imp::Analyzer> {
            self.inner
                .as_mut()
                .ok_or_else(|| PyValueError::new_err("this Analyzer has finished"))
        }
    }

    #[pymethods]
    impl Analyzer {
        /// An analysis of `channels` interleaved channels at `sr`, with the tempo and the key
        /// found on the first `max_seconds` of the track only (the whole track when None),
        /// which bounds their memory.
        #[new]
        #[pyo3(signature = (sr, channels, points_per_second = imp::POINTS_PER_SECOND, max_seconds = None))]
        fn new(
            sr: u32,
            channels: usize,
            points_per_second: f64,
            max_seconds: Option<f64>,
        ) -> PyResult<Self> {
            let a = ok(imp::Analyzer::with_points_per_second(
                sr,
                channels,
                points_per_second,
            ))?;
            let a = match max_seconds {
                Some(s) => ok(a.with_max_seconds(s))?,
                None => a,
            };
            Ok(Self { inner: Some(a) })
        }

        /// Room for `frames` more frames.
        fn reserve(&mut self, frames: usize) -> PyResult<()> {
            self.live()?.reserve(frames);
            Ok(())
        }

        /// The number of frames pushed so far.
        #[getter]
        fn frames(&mut self) -> PyResult<u64> {
            Ok(self.live()?.frames())
        }

        /// Adds interleaved samples (whole frames, finite values).
        fn push(&mut self, x: Samples<'_>) -> PyResult<()> {
            ok(self.live()?.push(&slice(&x)))
        }

        /// The analysis of everything pushed, as a dict. The Analyzer cannot be used after it.
        fn finish<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
            self.live()?;
            let a = self.inner.take().expect("checked above");
            analysis_dict(py, ok(a.finish())?)
        }
    }
}
