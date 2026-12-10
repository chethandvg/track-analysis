# SPDX-License-Identifier: Apache-2.0
# SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
"""The shared golden vectors, checked against the Python bindings, and the whole-track analysis."""

from pathlib import Path

import numpy as np
import pytest
import track_analysis as ta
from evidence_kernel.vectors import check_dir

VECTORS = Path(__file__).resolve().parents[3] / "vectors"


def plain(value):
    """numpy arrays and tuples as lists, inside dicts and lists too, for the vector comparison."""
    if isinstance(value, np.ndarray):
        return value.tolist()
    if isinstance(value, dict):
        return {k: plain(v) for k, v in value.items()}
    if isinstance(value, list | tuple):
        return [plain(v) for v in value]
    return value


def by_name(module):
    """Every public function of `module`, under its own name, returning plain values."""

    def wrap(fn):
        return lambda *args: plain(fn(*args))

    return {name: wrap(fn) for name, fn in vars(module).items() if callable(fn) and not name.startswith("_")}


def clicks(seconds: int, sr: int = 44100) -> np.ndarray:
    """Stereo clicks at 120 bpm (a decaying burst every 0.5 s), interleaved, float32."""
    k = np.arange(seconds * sr) % (sr // 2)
    left = np.where(k < 400, 0.9 * np.exp(-k / 80), 0.0).astype(np.float32)
    return np.stack([left, left * np.float32(0.5)], axis=1).reshape(-1)


def test_golden_vectors():
    assert check_dir(VECTORS, by_name(ta)) > 0


def test_a_whole_track_in_one_call_and_in_chunks():
    x = clicks(20)
    whole = ta.analyze(x, 2, 44100)
    values = whole["peaks"]["values"]
    assert isinstance(values, np.ndarray) and values.dtype == np.float32 and values.shape == (3 * 2000,)
    assert whole["fingerprint"] == ta.fingerprint(x, 2, 44100)
    assert abs(whole["tempo"]["bpm"] - 120) < 0.01
    assert whole["tempo"]["grid"]["bar_beat"] == 0 and len(whole["tempo"]["alternatives"]) == 6
    assert whole["frames"] == 20 * 44100 and whole["duration_s"] == 20.0
    g = whole["tempo"]["grid"]
    for c in whole["tempo"]["alternatives"]:
        assert 0 <= c["phase"] < c["den"]
        assert c["grid"] == ta.grid_scale(g["first_beat"], g["bpm"], g["bar_beat"], c["num"], c["den"], c["phase"])

    a = ta.Analyzer(44100, 2)
    a.reserve(20 * 44100)
    for i in range(0, x.size, 2 * 12345):
        a.push(x[i : i + 2 * 12345])
    assert a.frames == 20 * 44100
    assert plain(a.finish()) == plain(whole)
    with pytest.raises(ValueError, match="finished"):
        a.push(x)
    # float64 input is converted to float32 first, so it gives the same answers.
    assert ta.fingerprint(x.astype(np.float64), 2, 44100) == whole["fingerprint"]
    assert np.array_equal(ta.mono_mix(x, 2), x[0::2] * np.float32(0.75))
    # The tempo and the key from the first 15 s only; the peaks and the fingerprint of all 20 s.
    start = ta.Analyzer(44100, 2, max_seconds=15.0)
    start.push(x)
    part = start.finish()
    assert part["fingerprint"] == whole["fingerprint"] and abs(part["tempo"]["bpm"] - 120) < 0.5
    with pytest.raises(ValueError, match="seconds"):
        ta.Analyzer(44100, 2, max_seconds=0.0)


def test_errors_and_constants():
    with pytest.raises(ValueError, match="whole number of frames"):
        ta.band_peaks([0.1, 0.2, 0.3], 2, 44100, 100.0)
    with pytest.raises(ValueError, match="MIN_SR"):
        ta.Analyzer(4000, 1)
    with pytest.raises(ValueError, match="refused"):
        ta.analyze_tempo(np.zeros(44100, np.float32), 44100)
    with pytest.raises(OverflowError):
        ta.fingerprint([0.0], 1, -1)
    with pytest.raises(TypeError):
        ta.grid_new(0.0, 120.0, 0.5)
    assert ta.analyze(np.zeros(44100, np.float32), 1, 44100)["tempo"] is None
    assert ta.grid_new(-0.2, 120.0, 0) == {"first_beat": 0.3, "bpm": 120.0, "bar_beat": 3}
    assert (ta.POINTS_PER_SECOND, ta.BEATS_PER_BAR, ta.MIN_BPM, ta.MAX_BPM) == (100.0, 4, 40.0, 240.0)
    assert ta.TEMPO_RATIOS == [(1, 2), (2, 1), (2, 3), (3, 2), (3, 4), (4, 3)]
