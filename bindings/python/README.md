# Track analysis: Python bindings

Python bindings for [track-analysis](https://github.com/chethandvg/track-analysis), built from the Rust core with PyO3 and maturin. Function names and results are identical to the Rust crate; the shared golden vectors check it in CI.

```bash
pip install track-analysis
```

```python
import numpy as np
import track_analysis as ta

x = np.zeros(2 * 44100, dtype=np.float32)  # decoded audio, interleaved stereo
a = ta.analyze(x, 2, 44100)  # a dict: fingerprint, peaks (values as a numpy array), tempo, key
print(a["fingerprint"], a["peaks"]["values"].shape, a["tempo"], a["key"])

an = ta.Analyzer(44100, 2)  # the same, fed in chunks
an.push(x)
print(an.finish()["frames"])

short = ta.Analyzer(44100, 2, max_seconds=120.0)  # tempo and key from the first 2 minutes only
```

Samples are float32 numpy arrays (other numbers are converted), interleaved, with the channel count as an argument. A grid is passed as its three numbers, `first_beat, bpm, bar_beat`, and comes back as a dict of them; `grid_scale(first_beat, bpm, bar_beat, num, den, beat=0)` goes through beat `beat` of the grid, counted from its first bar start. Each of `a["tempo"]["alternatives"]` carries its own grid and the `phase` (that beat) it was made with. With `max_seconds`, the tempo and the key are found on the start of the track only, which bounds their memory; the peaks and the fingerprint still cover all of it. Invalid input raises `ValueError` (`OverflowError` or `TypeError` for a bad whole number). The package needs numpy.

Wheels are published for Linux (x86-64 and arm64, glibc 2.17 or later), macOS (Intel and Apple silicon) and Windows (x86-64), for CPython 3.10 or later. On any other platform or interpreter (PyPy, free-threaded CPython) pip builds the source package, which needs a Rust toolchain; those builds are not tested.
