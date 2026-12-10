# SPDX-License-Identifier: Apache-2.0
# SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
"""Write the golden vectors for track-analysis from independent references.

Nothing here calls this crate's code. The references:

* the mono mix: numpy float32 sums in channel order, divided by the channel count;
* the peaks: numpy windows (the largest absolute value per window, cast to float32) over the
  bands of mixing-core's own split, from its Python package (mixing-core's vectors check that
  split against scipy). So these cases check the mix, the windows and the rate; the split is
  mixing-core's, the one the whole project uses;
* the fingerprint: the byte stream built with struct, hashed by a transcription of the XXH64
  specification in plain Python, checked here against the xxhash package (the binding of the
  reference C library) when it is installed;
* the grid, the taps and the tempo alternatives: exact fractions;
* the key names: key signatures counted on the circle of fifths.

Run with numpy and mixing-core installed (xxhash optional, for the cross-check):

    python vectors/generate.py
"""

from __future__ import annotations

import json
import math
import struct
from fractions import Fraction as F
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
RNG = np.random.default_rng(20261210)
EXACT = {"rel": 0.0, "abs": 0.0}
TIGHT = {"rel": 1e-12, "abs": 1e-12}


def write(name: str, description: str, cases: list[dict], tolerance: dict) -> None:
    """One case per line, so that diffs show which cases changed."""
    doc = {"schema": "golden-vectors@1", "description": description, "tolerance": tolerance, "cases": cases}
    head = json.dumps({k: doc[k] for k in ("schema", "description", "tolerance")}, indent=1, ensure_ascii=False)
    body = ",\n".join("  " + json.dumps(c, ensure_ascii=False) for c in cases)
    text = head[:-2] + ',\n "cases": [\n' + body + "\n ]\n}\n"
    assert json.loads(text) == doc
    (HERE / f"{name}.json").write_text(text, encoding="utf-8", newline="\n")  # LF on every platform


def case(claim: str, fn: str, args: list, expected, note: str | None = None, tolerance: dict | None = None) -> dict:
    c = {"claim": claim, "fn": fn, "args": args, "expected": expected}
    if tolerance is not None:
        c["tolerance"] = tolerance
    if note:
        c["note"] = note
    return c


def error(fn: str, args: list, note: str) -> dict:
    return {"claim": "analysis:INPUT-VALIDATION", "fn": fn, "args": args, "error": True, "note": note}


def signal(frames: int, channels: int, amp: float = 1.0) -> list[float]:
    return [round(float(v), 6) for v in RNG.uniform(-amp, amp, frames * channels)]


def f32(x: list[float]) -> np.ndarray:
    """The samples as the bindings take them: each JSON number rounded to the nearest float32."""
    return np.asarray(x, dtype=np.float64).astype(np.float32)


# The mono mix and the peaks ----------------------------------------------------------------


def mono(x: list[float], channels: int) -> np.ndarray:
    frames = f32(x).reshape(-1, channels)
    total = frames[:, 0].copy()
    for c in range(1, channels):
        total = (total + frames[:, c]).astype(np.float32)
    return (total / np.float32(channels)).astype(np.float32)


def peaks(x: list[float], channels: int, sr: int, pps: float) -> dict:
    import mixing_core

    hop = max(1, math.floor(F(sr) / F(pps) + F(1, 2)))
    m = mono(x, channels).astype(np.float64)
    low, mid, high = (np.abs(b) for b in mixing_core.split(m, 1, sr))
    values = []
    for start in range(0, m.size, hop):
        w = slice(start, start + hop)
        values += [float(np.float32(b[w].max())) for b in (low, mid, high)]
    return {"sample_rate": sr, "hop": hop, "points_per_second": sr / hop, "values": values}


def mono_cases() -> list[dict]:
    claim = "analysis:MONO-MIX"
    cases = []
    for frames, channels in [(5, 1), (7, 2), (6, 3), (0, 2)]:
        x = signal(frames, channels)
        cases.append(case(claim, "mono_mix", [x, channels], [float(v) for v in mono(x, channels)]))
    return cases


def peak_cases() -> list[dict]:
    claim = "analysis:PEAKS"
    cases = []
    for frames, channels, sr, pps, note in [
        (1000, 1, 8000, 100.0, "hop 80, 13 points, the last one shorter"),
        (600, 2, 8000, 300.0, "hop round(26.67) = 27"),
        (2000, 3, 44100, 100.0, "hop 441"),
        (900, 1, 48000, 1000.0, "hop 48, short windows"),
        (0, 2, 44100, 100.0, "no frames, no points"),
    ]:
        x = signal(frames, channels, 0.9)
        cases.append(case(claim, "band_peaks", [x, channels, sr, pps], peaks(x, channels, sr, pps), note))
    # A loud 60 Hz tone: the low band holds nearly all of it.
    t = np.arange(1600) / 8000
    tone = [round(float(v), 6) for v in 0.8 * np.sin(2 * np.pi * 60 * t)]
    cases.append(case(claim, "band_peaks", [tone, 1, 8000, 100.0], peaks(tone, 1, 8000, 100.0), "60 Hz tone"))
    return cases


# The fingerprint -----------------------------------------------------------------------------

P1, P2, P3, P4, P5 = (
    0x9E3779B185EBCA87,
    0xC2B2AE3D27D4EB4F,
    0x165667B19E3779F9,
    0x85EBCA77C2B2AE63,
    0x27D4EB2F165667C5,
)
M64 = (1 << 64) - 1


def rotl(x: int, r: int) -> int:
    return ((x << r) | (x >> (64 - r))) & M64


def xxh_round(acc: int, lane: int) -> int:
    return (rotl((acc + lane * P2) & M64, 31) * P1) & M64


def xxh64(data: bytes, seed: int = 0) -> int:
    """XXH64 as its specification describes it, in plain Python."""
    n, i = len(data), 0
    lane = lambda at, size: int.from_bytes(data[at : at + size], "little")  # noqa: E731
    if n >= 32:
        v = [(seed + P1 + P2) & M64, (seed + P2) & M64, seed, (seed - P1) & M64]
        while i + 32 <= n:
            v = [xxh_round(v[j], lane(i + 8 * j, 8)) for j in range(4)]
            i += 32
        acc = (rotl(v[0], 1) + rotl(v[1], 7) + rotl(v[2], 12) + rotl(v[3], 18)) & M64
        for vj in v:
            acc = (((acc ^ xxh_round(0, vj)) * P1) + P4) & M64
    else:
        acc = (seed + P5) & M64
    acc = (acc + n) & M64
    while i + 8 <= n:
        acc = (rotl(acc ^ xxh_round(0, lane(i, 8)), 27) * P1 + P4) & M64
        i += 8
    if i + 4 <= n:
        acc = (rotl(acc ^ ((lane(i, 4) * P1) & M64), 23) * P2 + P3) & M64
        i += 4
    while i < n:
        acc = (rotl(acc ^ ((data[i] * P5) & M64), 11) * P1) & M64
        i += 1
    acc ^= acc >> 33
    acc = (acc * P2) & M64
    acc ^= acc >> 29
    acc = (acc * P3) & M64
    return acc ^ (acc >> 32)


def to_i16(v: np.float32) -> int:
    """round(x * 32768), halves away from 0, limited to the 16-bit range."""
    y = float(v) * 32768.0  # exact: a float32 times a power of two
    r = math.copysign(math.floor(abs(y) + 0.5), y)
    return int(min(max(r, -32768.0), 32767.0))


def fingerprint(x: list[float], channels: int, sr: int) -> str:
    samples = f32(x)
    data = b"track-analysis fingerprint 1" + struct.pack("<II", sr, channels)
    data += struct.pack(f"<{samples.size}h", *(to_i16(v) for v in samples))
    data += struct.pack("<Q", samples.size // channels)
    h = xxh64(data)
    try:
        import xxhash
    except ImportError:
        pass
    else:
        assert h == xxhash.xxh64_intdigest(data), "the XXH64 transcription disagrees with xxhash"
    return f"{h:016x}"


def fingerprint_cases() -> list[dict]:
    # The transcription itself, on lengths that use every branch (and against xxhash if present).
    for n in (0, 1, 3, 4, 7, 8, 31, 32, 33, 100):
        data = bytes(range(n))
        try:
            import xxhash

            assert xxh64(data) == xxhash.xxh64_intdigest(data), n
        except ImportError:
            pass
    claim = "analysis:FINGERPRINT"
    edges = [0.0, 1.0, -1.0, 1.5, -7.0, 0.5 / 32768, -0.5 / 32768, 0.49 / 32768, 0.25 + 0.2 / 32768, 12345 / 32768]
    x = signal(300, 2)
    y = list(x)
    y[123] = round(y[123] + 1 / 32768, 9)
    cases = [
        case(claim, "fingerprint", [[], 1, 44100], fingerprint([], 1, 44100), "no samples"),
        case(claim, "fingerprint", [edges, 1, 48000], fingerprint(edges, 1, 48000), "rounding and limits"),
        case(claim, "fingerprint", [x, 2, 44100], fingerprint(x, 2, 44100), "stereo"),
        case(claim, "fingerprint", [y, 2, 44100], fingerprint(y, 2, 44100), "one sample one step higher"),
        case(claim, "fingerprint", [x, 2, 48000], fingerprint(x, 2, 48000), "another sample rate"),
        case(claim, "fingerprint", [x, 1, 44100], fingerprint(x, 1, 44100), "the same numbers as one channel"),
    ]
    assert len({c["expected"] for c in cases}) == len(cases)
    return cases


# The grid, the taps and the tempo alternatives (exact fractions) -------------------------------


def grid_ref(beat, bpm, bar_beat: int) -> tuple:
    beat, bpm = F(beat), F(bpm)
    period = 60 / bpm
    k = math.floor(beat / period)
    return beat - k * period, bpm, (k + bar_beat) % 4


def as_json(g: tuple) -> dict:
    first, bpm, bar = g
    return {"first_beat": float(first), "bpm": float(bpm), "bar_beat": bar}


def anchor(g: tuple):
    first, bpm, bar = g
    return first + bar * 60 / bpm


def round_half_up(x: F) -> int:
    return math.floor(x + F(1, 2))


def taps_ref(taps: list[float]) -> tuple:
    t = [F(v) for v in taps]
    gaps = sorted(b - a for a, b in zip(t, t[1:], strict=False))
    mid = len(gaps) // 2
    step = gaps[mid] if len(gaps) % 2 else (gaps[mid - 1] + gaps[mid]) / 2
    beats, n = [F(0)], 0
    for a, b in zip(t, t[1:], strict=False):
        n += max(1, round_half_up((b - a) / step))
        beats.append(F(n))
    mx, my = sum(beats) / len(beats), sum(t) / len(t)
    slope = sum((x - mx) * (y - my) for x, y in zip(beats, t, strict=True)) / sum((x - mx) ** 2 for x in beats)
    return grid_ref(my - slope * mx, 60 / slope, 0)


def grid_cases() -> list[dict]:
    cases = []
    claim = "analysis:GRID-CODE"
    for beat, bpm, bar in [
        (10.3, 120.0, 0),
        (-0.2, 120.0, 0),
        (2.0, 120.0, -1),
        (0.6, 58.0, 0),
        (1234.567, 128.0, 2),
        (0.0, 1000.0, 0),
        (100.0, 0.5, 7),
        (-987.654, 174.0, -6),
    ]:
        cases.append(case(claim, "grid_new", [beat, bpm, bar], as_json(grid_ref(beat, bpm, bar))))
    for g, s in [((0.25, 120.0, 2), 0.3), ((0.25, 120.0, 2), -1.0), ((0.0, 174.0, 0), 0.0123), ((0.4, 128.0, 3), 0.0)]:
        r = grid_ref(*g)
        cases.append(case(claim, "grid_shift", [*g, s], as_json(grid_ref(anchor(r) + F(s), r[1], 0))))
    for g, num, den in [
        ((0.25, 120.0, 2), 1, 2),
        ((0.25, 120.0, 2), 2, 1),
        ((0.1, 110.0, 0), 1, 2),
        ((0.1, 84.753, 0), 4, 3),
        ((0.1, 71.329, 1), 3, 2),
        ((0.37, 160.0, 3), 3, 4),
        ((0.2, 90.0, 1), 2, 3),
    ]:
        r = grid_ref(*g)
        cases.append(case(claim, "grid_scale", [*g, num, den], as_json(grid_ref(anchor(r), r[1] * num / den, 0))))
    # Through another beat of the grid, counted from its first bar start (the optional sixth argument).
    for g, num, den, beat in [
        ((0.1, 71.329, 1), 3, 2, 1),
        ((0.95, 80.0, 0), 3, 2, 1),
        ((0.37, 160.0, 3), 3, 4, 3),
        ((0.25, 120.0, 2), 1, 2, -1),
        ((0.2, 90.0, 1), 4, 3, 2),
    ]:
        r = grid_ref(*g)
        through = anchor(r) + beat * 60 / r[1]
        cases.append(case(claim, "grid_scale", [*g, num, den, beat], as_json(grid_ref(through, r[1] * num / den, 0))))
    for g, t in [((0.25, 120.0, 2), 2.26), ((0.25, 120.0, 2), -3.3), ((0.6, 58.0, 0), 61.0)]:
        r = grid_ref(*g)
        k = round_half_up((F(t) - r[0]) / (60 / r[1]))
        cases.append(case(claim, "grid_bar_start_at", [*g, t], as_json((r[0], r[1], k % 4))))
    taps = "analysis:TAP-FIT-CODE"
    period = F(60, 124)
    jittered = [
        round(float(3 + k * period + (F(12, 1000) if k % 2 == 0 else F(-12, 1000))), 6)
        for k in range(40)
        if k % 13 != 5
    ]
    for t, note in [
        ([1.0, 1.5], "two taps"),
        ([0.5, 1.0, 1.5, 2.0, 2.5], "even taps"),
        (jittered, "taps 12 ms early and late in turn at 124 bpm, three beats missed"),
        ([10.0, 10.61, 11.2, 11.83, 12.41, 13.0], "uneven taps"),
    ]:
        cases.append(case(taps, "grid_from_taps", [t], as_json(taps_ref(t)), note))
    return cases


def alternative_cases() -> list[dict]:
    claim = "analysis:TEMPO-ALTERNATIVES"
    ratios = [(1, 2), (2, 1), (2, 3), (3, 2), (3, 4), (4, 3)]
    cases = []
    for bpm in [110.0, 200.0, 30.0, 84.753, 160.0, 80.0, 120.0, 71.329]:
        alts = [(F(bpm) * n / d, n, d) for n, d in ratios]
        expected = [{"bpm": float(b), "num": n, "den": d} for b, n, d in alts if 40 <= b <= 240]
        cases.append(case(claim, "tempo_alternatives", [bpm], expected))
    return cases


# Key names ---------------------------------------------------------------------------------------

SHARP_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
FLAT_NAMES = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"]


def key_name(tonic: int, minor: bool) -> str:
    """Spelt with the signature that has the fewest accidentals; with six either way, F# major and Eb minor."""
    sharps = ((tonic + 3 if minor else tonic) * 7) % 12  # sharps of the (relative) major's signature
    use_sharps = sharps < 6 or (sharps == 6 and not minor)
    return (SHARP_NAMES if use_sharps else FLAT_NAMES)[tonic] + ("m" if minor else "")


def key_cases() -> list[dict]:
    claim = "analysis:KEY-NAMES"
    return [case(claim, "key_name", [t, m], key_name(t, m)) for m in (False, True) for t in range(12)]


def error_cases() -> list[dict]:
    x = signal(10, 2)
    return [
        error("mono_mix", [x[:-1], 2], "not a whole number of frames"),
        error("mono_mix", [x, 0], "no channels"),
        error("mono_mix", [x, 33], "more than 32 channels"),
        error("band_peaks", [x, 2, 4000, 100.0], "sample rate below 8 kHz"),
        error("band_peaks", [x, 2, 8000, 0.0], "no points"),
        error("band_peaks", [x, 2, 8000, 8001.0], "more points than samples a second"),
        error("band_peaks", [x, 2.5, 8000, 100.0], "channels not whole"),
        error("fingerprint", [x, 3, 44100], "not a whole number of frames"),
        error("fingerprint", [x, 2, 7999], "sample rate below 8 kHz"),
        error("tempo_alternatives", [0.0], "no tempo"),
        error("tempo_alternatives", [-5.0], "negative tempo"),
        error("grid_new", [0.0, 0.0, 0], "tempo 0"),
        error("grid_new", [0.0, 1000.5, 0], "above MAX_GRID_BPM"),
        error("grid_new", [2e9, 120.0, 0], "beat beyond MAX_SECONDS"),
        error("grid_new", [0.0, 120.0, 0.5], "bar beat not whole"),
        error("grid_shift", [0.0, 120.0, 0, 1.5e9], "shift beyond MAX_SECONDS"),
        error("grid_scale", [0.0, 120.0, 0, 0, 1], "num 0"),
        error("grid_scale", [0.0, 120.0, 0, 1, 0], "den 0"),
        error("grid_scale", [0.0, 600.0, 0, 2, 1], "double of 600 bpm is above MAX_GRID_BPM"),
        error("grid_scale", [0.0, 120.0, 0, -1, 2], "negative num"),
        error("grid_scale", [0.0, 120.0, 0, 3, 2, 0.5], "beat not whole"),
        error("grid_scale", [0.0, 120.0, 0, 1, 2, 3000000000], "through a beat beyond MAX_SECONDS"),
        error("grid_bar_start_at", [0.0, 120.0, 0, 3e9], "time beyond MAX_SECONDS"),
        error("grid_from_taps", [[1.0]], "one tap"),
        error("grid_from_taps", [[1.0, 1.0]], "taps not rising"),
        error("grid_from_taps", [[2.0, 1.0, 3.0]], "taps not rising"),
        error("key_name", [12, False], "tonic above 11"),
        error("key_name", [-1, True], "negative tonic"),
        error("key_name", [2.5, True], "tonic not whole"),
    ]


if __name__ == "__main__":
    write("mono", "The mono mix: the mean of each frame's channels, in float32.", mono_cases(), EXACT)
    write(
        "peaks",
        "Peaks per band: the largest |band| per window of mixing-core's split of the mono mix, as float32.",
        peak_cases(),
        EXACT,
    )
    write(
        "fingerprint",
        "The fingerprint: XXH64 of the header, the 16-bit samples and the frame count.",
        fingerprint_cases(),
        EXACT,
    )
    write(
        "grid",
        "The beat grid and its corrections, against exact fractions.",
        grid_cases() + alternative_cases() + key_cases(),
        TIGHT,
    )
    write("errors", "Invalid input is rejected by every binding.", error_cases(), EXACT)
