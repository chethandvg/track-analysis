# Track analysis

**Track analysis for a DJ app: waveform peaks per band, tempo with its corrections, beat grid, key and a fingerprint, measured against tracks with known answers.**

[![CI](https://github.com/chethandvg/track-analysis/actions/workflows/ci.yml/badge.svg)](https://github.com/chethandvg/track-analysis/actions/workflows/ci.yml)
[![Proofs](https://github.com/chethandvg/track-analysis/actions/workflows/proofs.yml/badge.svg)](https://github.com/chethandvg/track-analysis/actions/workflows/proofs.yml)
[![Licence](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)
[![crates.io](https://img.shields.io/crates/v/track-analysis)](https://crates.io/crates/track-analysis)
[![PyPI](https://img.shields.io/pypi/v/track-analysis)](https://pypi.org/project/track-analysis/)
[![npm](https://img.shields.io/npm/v/@chethandvg/track-analysis)](https://www.npmjs.com/package/@chethandvg/track-analysis)

Part of **[Frequencies of Life](https://chethandvg.github.io/frequencies-of-life/)**, open code for the rhythms of life in which every claim says how it is known: proved, verified, tested, referenced or assumed.

## What is in it

Everything a DJ app needs to know about a track before it plays it, computed once, on the device:

- **Waveform peaks per band** (`band_peaks`, `PeakMeter`): for every 10 ms (100 points a second), the loudest sample of the low, mid and high band, from [mixing-core](https://github.com/chethandvg/mixing-core)'s three-band split, the same split the EQ, the meters and the cables use. Five minutes are 30,000 points, 360 kB as 32-bit floats (computed).
- **Tempo** (`analyze_tempo`): from [stratum-dsp](https://crates.io/crates/stratum-dsp) 2.2.0's tempo and beat tracker, with the half, double, 2/3, 3/2, 3/4 and 4/3 tempos offered as alternatives (`tempo_alternatives`), because a tracker can lock onto a related tempo. Each alternative of a track comes with its own grid, ready to use (`Correction`).
- **Beat grid** (`Grid`): a first beat, the tempo and which beat starts a bar, with the corrections a person makes: move it (`shifted`), halve, double or scale it by any alternative (`scaled`, `scaled_at`), say "this beat is the one" (`with_bar_start_at`), or tap it (`from_taps`). A tracker that locked onto two thirds of the tempo puts every second beat between two true beats, so the grid at 3/2 can lie on the beats or half a beat off, depending on which of its beats it goes through. `best_phase` chooses that beat from the audio: the one whose beats meet the most note onsets in the band peaks. The grid that comes with each alternative uses that choice; the other choices stay one call away (`scaled_at`).
- **Key** (`analyze_key`): stratum-dsp's key, its confidence and a short name such as `F#m`.
- **Fingerprint** (`fingerprint`): a 64-bit hash of the decoded audio as 16-bit samples, so that a track is analysed once and its results are kept under this key.
- **All at once** (`Analyzer`, `analyze`): fed in chunks as they arrive, in a Web Worker through the WebAssembly build ([`worker.mjs`](bindings/wasm/worker.mjs)), or from Python.

stratum-dsp's `analyze_audio` panics in WebAssembly (it reads the clock to time itself), so this crate calls its `analyze_bpm` and `analyze_key` instead. The tracker's own bar starts are never used: on the test set they were wrong on 16 of 19 tracks. The first beat it finds is taken as a bar start until the person sets one.

## Claims and evidence

<!-- claims-table:start -->
| Claim | Level | Statement | Evidence |
|---|---|---|---|
| `analysis:GRID-CANONICAL` | P | For a grid with first beat t, period T, n beats in a bar and beat b starting a bar (beat k at t + k·T, bar starts at the beats b + n·m), carrying the first beat back by any whole number k of beats (to t − k·T) and counting the bar start k beats further, modulo n, gives exactly the same set of beats and the same set of bar starts; and for T > 0, carried back by ⌊t/T⌋ beats the first beat lies in [0, T). So the one form Grid keeps (0 ≤ first beat < period, 0 ≤ bar beat < 4) moves no beat and no bar start. | [`TrackAnalysis.canonical`](proofs/TrackAnalysis/Grid.lean) |
| `analysis:GRID-SCALE` | P | For a grid through a bar start a with period T > 0 and a tempo ratio p/q in lowest terms (p, q > 0), the grid through a with period T·q/p (the tempo times p/q) contains beat j of the old grid, counted from a, exactly when q divides j. So halving the tempo keeps every second beat from the bar start and no other, doubling keeps every beat, and scaling by p/q and then q/p gives back the period. | [`TrackAnalysis.scale_keeps`](proofs/TrackAnalysis/Grid.lean) |
| `analysis:TAP-FIT` | P | For any beat numbers x_1 … x_n that are not all equal and taps lying exactly on a grid, y_i = a + T·x_i, the least-squares line through the points (x_i, y_i) has slope T and value a at x = 0: exact taps give back the period and the time of beat 0, also when beats were skipped. | [`TrackAnalysis.tap_fit_exact`](proofs/TrackAnalysis/Taps.lean) |
| `analysis:TEMPO-RATIOS` | P | The six tempo ratios offered as alternatives, 1/2, 2, 2/3, 3/2, 3/4 and 4/3, contain the inverse of each of them, so a tempo read as r times the true tempo for any r in the list is turned back into the true tempo by a ratio in the list. | [`TrackAnalysis.misread_corrected`](proofs/TrackAnalysis/Tempo.lean) |
| `analysis:GRID-CODE` | T | Grid::new (any beat, tempo and bar beat, including negative ones), shifted, scaled (1/2, 2, 2/3, 3/2, 3/4 and 4/3, through the first bar start and, by scaled_at, through beats before and after it) and with_bar_start_at match the same rules computed in exact fractions within 1e-12 (the bar beat exactly) in 27 cases, and a first beat just below a whole period or at −1e-300 still lands in [0, period). | [`vectors/grid.json`](vectors/grid.json), [`src/grid.rs`](src/grid.rs) |
| `analysis:TAP-FIT-CODE` | T | Grid::from_taps matches the same numbering and least-squares fit in exact fractions within 1e-12 for two taps, even taps, uneven taps and 37 taps 12 ms early and late in turn at 124 bpm with three beats missed (there it gives 124 bpm within 0.05 and the first tap within 10 ms). | [`vectors/grid.json`](vectors/grid.json), [`src/grid.rs`](src/grid.rs) |
| `analysis:TEMPO-ALTERNATIVES` | T | tempo_alternatives returns bpm·num/den for each of the six ratios, in their order, keeping those from 40 to 240 bpm (both included), within 1e-12 of exact fractions for 8 tempos from 30 to 200 bpm. | [`vectors/grid.json`](vectors/grid.json), [`src/tempo.rs`](src/tempo.rs) |
| `analysis:KEY-NAMES` | T | key_name spells each of the 24 keys with the key signature that has the fewest accidentals (F# major and Eb minor, which have six either way, are spelt so), as counted independently on the circle of fifths. | [`vectors/grid.json`](vectors/grid.json), [`src/key.rs`](src/key.rs) |
| `analysis:MONO-MIX` | T | mono_mix returns, bit for bit, the sum of each frame's channels in channel order divided by the channel count, in 32-bit floats, as numpy computes it; one channel is returned unchanged. | [`vectors/mono.json`](vectors/mono.json), [`src/mono.rs`](src/mono.rs) |
| `analysis:PEAKS` | T | band_peaks returns, bit for bit, the largest absolute value of each band of mixing-core's three-band split of the mono mix in each window of round(sr / points per second) frames, as 32-bit floats: all 240 values of 6 cases (1 to 3 channels, 8 to 48 kHz, 100 to 1000 points a second) equal a numpy reference over mixing-core's own split; there are ceil(frames / hop) points; the result does not depend on how the audio is cut into chunks; a 60 Hz tone shows in the low band and a 6 kHz tone in the high band. | [`vectors/peaks.json`](vectors/peaks.json), [`src/peaks.rs`](src/peaks.rs), [`src/analyzer.rs`](src/analyzer.rs) |
| `analysis:FINGERPRINT` | T | fingerprint equals the XXH64 hash (seed 0) of the text 'track-analysis fingerprint 1', the sample rate and channel count (32-bit), every sample as round(x·32768) limited to 16 bits (halves away from 0), and the frame count (64-bit), all little-endian, as computed by a plain-Python transcription of the XXH64 specification that agreed with the xxhash package 4.1.0 (the binding of the reference C library) on all 6 cases and on 10 byte strings from 0 to 100 bytes; one sample one 16-bit step higher, another sample rate or another channel count changes it; chunks give the same result as the whole buffer; and the 38 renders of the test set gave 38 different fingerprints. | [`vectors/fingerprint.json`](vectors/fingerprint.json), [`src/fingerprint.rs`](src/fingerprint.rs), [`src/analyzer.rs`](src/analyzer.rs) |
| `analysis:TEMPO-MEASURED` | T | On the 19 rendered tracks of 90 s (55 to 175 bpm), analyze_tempo (stratum-dsp 2.2.0's analyze_bpm) found the tempo within 4 % on 16 of 19 at 44.1 kHz and 14 of 19 at 48 kHz, within 0.004 bpm where it did. Every miss was brought within 4 % by one alternative: double tempo by 1/2 (55, 70 and 80 bpm at both rates) and, at 48 kHz, 105.5 bpm read as 70.327 by 3/2. One of those is still wrong: at 48 kHz the 105.5 bpm track with a bright bass was read as 72.527 (11/16 of the tempo), and 3/2 gives 108.79 bpm, so that track needs taps. In a sweep of every whole tempo from 90 to 160 bpm and 105.5 in two styles of the set, it missed 2 of 144 at 44.1 kHz and 4 of 144 at 48 kHz, all in the four-to-the-floor style, each read at two thirds or three quarters of the tempo, and an alternative gave each true tempo within 0.010 bpm. | [`examples/measure/main.rs`](examples/measure/main.rs), [`results/native.md`](results/native.md), [`results/sweep.md`](results/sweep.md) |
| `analysis:GRID-MEASURED` | T | On the same tracks the grid was scored as the analysis gives it, never moved by looking at the answers: the tracker's grid (its first beat carried back to the start, at its tempo) where the tempo was right, and otherwise the grid that comes with the correction giving the true tempo, through the phase that best_phase chose from the audio. It stayed within 20 ms of every true beat over 90 s on 19 of 19 tracks at 44.1 kHz (worst 14.7 ms) and 18 of 19 at 48 kHz (the other is the track read at 11/16 of its tempo). Of the corrected grids, 3 of 3 and 4 of 5 held; through the tracker's first bar start (phase 0) 3 of 3 and 3 of 5 would have, because at 48 kHz the 105.5 bpm track read at two thirds needed phase 1 (281.4 ms off at phase 0, 11.4 ms at phase 1), which best_phase chose; for the six halvings it chose phase 0, which held. The first beat was the true first beat on 19 of 19 and 18 of 19; taking the tracker's first beat as a bar start put every bar start right on 18 of 19 and 16 of 19 (after the quiet intro of t09 the tracker's first beat is the second beat of the bar, and after a correction by 3/2 the bar start is a guess). In the tempo sweep, the grids of all six corrections held within 11.4 ms over 90 s; one of them needed phase 1 and got it. | [`examples/measure/main.rs`](examples/measure/main.rs), [`results/native.md`](results/native.md), [`results/sweep.md`](results/sweep.md) |
| `analysis:PHASE-MEASURED` | T | On the rendered tracks whose own grid held within 20 ms (16 at 44.1 kHz, 14 at 48 kHz), misreads were simulated from that grid: for each correction num/den with more than one phase (1/2, 2/3, 3/2, 3/4 and 4/3), the grid a tracker locked onto den/num of the tempo would give, through each of num neighbouring beats and with each of its next den beats as its bar start. Grid::best_phase on the track's own peaks chose the phase that puts the corrected grid on the beats (within 0.05 of a beat) in 608 of 608 cases at 44.1 kHz and 532 of 532 at 48 kHz. | [`examples/measure/main.rs`](examples/measure/main.rs), [`results/native.md`](results/native.md), [`src/grid.rs`](src/grid.rs) |
| `analysis:START-MEASURED` | T | With the tempo and the key found on the first 60 s of each 90-s track only (Analyzer::with_max_seconds), the tempo was within 4 % on 16 of 19 tracks at both rates (every miss a double tempo, corrected by 1/2), the grid held within 20 ms of every true beat over the whole 90 s on 19 of 19 at both rates (worst 14.7 ms at 44.1 kHz and 19.0 ms at 48 kHz), the first beat was right on 19 of 19, every bar start on 18 of 19, and each key was the one found on the whole track. Tracks longer than 90 s, where the grid runs on further past the stretch it was found on, were not measured. | [`examples/measure/main.rs`](examples/measure/main.rs), [`results/native-max60.md`](results/native-max60.md), [`src/analyzer.rs`](src/analyzer.rs) |
| `analysis:KEY-MEASURED` | T | On the 18 rendered tracks with a key, analyze_key (stratum-dsp 2.2.0) gave the exact key on 16 at 44.1 kHz (the other 2, with a bright bass, the parallel key) and on 18 at 48 kHz; on the drums-only track it still named a key, with confidence 0.09 at 44.1 kHz and 0.25 at 48 kHz, below KEY_CONFIDENCE_MIN (0.3), while every keyed track scored 0.50 or more. | [`examples/measure/main.rs`](examples/measure/main.rs), [`results/native.md`](results/native.md) |
| `analysis:WASM-SAME` | T | Fed the same samples, the WebAssembly build in node 24 gave, on all 38 renders, the same fingerprint as the native build, every peak value bit for bit, the same tempo, the same corrections (tempo, ratio and phase, and the tempo and bar beat of their grids) and key (tonic, mode, name), and the same grids on 37; on the other (132 bpm at 48 kHz) the first beats differed by 3.7 nanoseconds; the analyser's confidence and clarity differed by at most 5.8e-6. In a Web Worker of headless Chromium 159 and Firefox 159, after the browser's own decodeAudioData, the tempo was the same as native on all 38, the first beat within 0.0002 ms, and the corrections' phases and the key the same; the decoded samples differ from the file's 16-bit values divided by 32768 by up to 0.89 of a 16-bit step, so there the fingerprints and peaks differ from native, while Chromium and Firefox gave the same fingerprints as each other on all 38 and a second decode gave the same samples. | [`bindings/wasm/bench/measure.mjs`](bindings/wasm/bench/measure.mjs), [`bindings/wasm/bench/browser.mjs`](bindings/wasm/bench/browser.mjs), [`results/wasm.md`](results/wasm.md), [`results/browser-chromium.md`](results/browser-chromium.md), [`results/browser-firefox.md`](results/browser-firefox.md) |
| `analysis:WASM-MEMORY` | T | In node, a fresh WebAssembly module analysing mono audio at 44.1 kHz grew to these sizes: analyze_tempo in one call 61.6 MiB for 1 minute, 152.9 for 2.5, 183.3 for 3, 461.7 for 3.5, 494.7 for 3.75, 659.4 for 5, 988.9 for 7.5 and 1,318.4 for 10 minutes, so about 61 MiB a minute up to 3 minutes, a step between 3 and 3.5 minutes, then about 132 MiB a minute; analyze_key 336.0 MiB and the whole analyze 710.3 MiB for 5 minutes in one call, and 659.8 MiB pushed in chunks as worker.mjs does. With the tempo and the key found on the first 120 s only (Analyzer::with_max_seconds), the chunked analysis reached 135.4 MiB for 5 minutes, 135.8 for 10, 137.1 for 30 and 139.2 for 60; on the first 60 s, 68.4 MiB for 5 minutes and 70.1 for 30. WebAssembly memory does not shrink, so a worker keeps its largest size until it ends. | [`bindings/wasm/bench/memory.mjs`](bindings/wasm/bench/memory.mjs) |
| `analysis:INPUT-VALIDATION` | T | Invalid input (a buffer that is not a whole number of frames, no channels or more than 32, a sample rate below 8 kHz, a sample that is not finite, no points a second or more than the sample rate, a tempo of 0 or below or above 1000 bpm for a grid, a time beyond 1e9 s, a ratio with a 0, a beat to scale through that is not whole or lies beyond 1e9 s, a length limit of 0 or below or beyond 1e9 s, fewer than two taps or taps not rising, a tonic outside 0 to 11, a fraction where a whole number is needed) is rejected with an error in every binding, never a panic; silence gives no tempo and no key in analyze instead of an error. | [`vectors/errors.json`](vectors/errors.json), [`src/lib.rs`](src/lib.rs), [`src/analyzer.rs`](src/analyzer.rs), [`bindings/python/tests/test_vectors.py`](bindings/python/tests/test_vectors.py), [`bindings/wasm/tests/vectors.test.mjs`](bindings/wasm/tests/vectors.test.mjs) |
| `analysis:RENDERED-ONLY` | M | The measured accuracy of tempo, grid and key holds for the rendered test set: steady tempo, 4/4, clean synthetic drums and harmony, one file per sample rate. Real music, tempo changes, other metres and decoded MP3 or AAC files were not measured. | assumption: The rendered tracks stand in for real dance music. stratum-dsp's own README reports 56.3 % exact key and 71.9 % tempo within 4 % on the GiantSteps set (not re-measured here). |
<!-- claims-table:end -->

Levels: **P** machine-checked proof (Lean 4) · **V** verified numerics · **T** tested · **R** referenced (DOI or PMID) · **M** model assumption.

## Use

**Rust**

```toml
[dependencies]
track-analysis = "0.1.0"
```

```rust
use track_analysis::{Analyzer, KEY_CONFIDENCE_MIN};

// Decoded audio, interleaved stereo at 44.1 kHz, pushed in chunks as it arrives. The tempo
// and the key are found on the first 2 minutes only, which bounds their memory (a value for
// the device's settings; leave it out to use the whole track).
let mut a = Analyzer::new(44_100, 2)?.with_max_seconds(120.0)?;
a.reserve(frames);
for chunk in samples.chunks(2 * 65_536) {
    a.push(chunk)?;
}
let track = a.finish()?; // keep it under track.fingerprint
if let Some(t) = &track.tempo {
    // The person hears that the tracker locked onto double the tempo: the half tempo comes
    // with its grid. They also say that the bar starts at the beat nearest 12.3 s.
    if let Some(half) = t.alternatives.iter().find(|c| (c.num, c.den) == (1, 2)) {
        let grid = half.grid.with_bar_start_at(12.3)?;
        println!("{} bpm, first beat {} s", grid.bpm(), grid.first_beat());
    }
}
if let Some(k) = track.key.filter(|k| k.confidence >= KEY_CONFIDENCE_MIN) {
    println!("key {}", k.name);
}
```

**Python** (wheels for the usual Linux, macOS and Windows platforms, listed in [bindings/python](bindings/python))

```bash
pip install track-analysis
```

```python
import numpy as np
import track_analysis as ta

x = np.zeros(2 * 44100, dtype=np.float32)  # decoded audio, interleaved stereo
a = ta.analyze(x, 2, 44100)
print(a["fingerprint"], a["peaks"]["values"].shape, a["tempo"], a["key"])
print(ta.tempo_alternatives(110.0))
print(ta.grid_scale(0.25, 110.0, 0, 1, 2))  # the grid at half the tempo
print(ta.grid_scale(0.25, 110.0, 0, 1, 2, 1))  # the same through the next beat: the other phase
an = ta.Analyzer(44100, 2, max_seconds=120.0)  # tempo and key from the first 2 minutes only
```

**JavaScript / WebAssembly** (for Node and browsers; more in [bindings/wasm](bindings/wasm))

```bash
npm install @chethandvg/track-analysis
```

In a browser the page decodes the file (`decodeAudioData` is not available in a worker) and hands the channels to `worker.mjs`, which analyses them off the page's thread:

```js
const worker = new Worker("/node_modules/@chethandvg/track-analysis/worker.mjs", { type: "module" });
const buffer = await new OfflineAudioContext(1, 1, 44100).decodeAudioData(await file.arrayBuffer());
const channels = Array.from({ length: buffer.numberOfChannels }, (_, c) => buffer.getChannelData(c).slice());
// maxSeconds (optional): tempo and key from the start of the track only, from the device's settings.
worker.postMessage({ id: 1, sampleRate: buffer.sampleRate, channels, maxSeconds: 120 }, channels.map((c) => c.buffer));
worker.onmessage = (e) => {
  // { id, progress } while it works, then { id, result } (or { id, error }).
  if (e.data.result) console.log(e.data.result.tempo, e.data.result.key);
};
```

A grid crosses the Python and JavaScript boundary as its three numbers: `grid_shift(first_beat, bpm, bar_beat, seconds)`, `grid_scale(first_beat, bpm, bar_beat, num, den, beat = 0)`, `grid_bar_start_at(first_beat, bpm, bar_beat, t)`, `grid_new(beat_s, bpm, bar_beat)` and `grid_from_taps(taps)` each return the new grid. In a result, each of `tempo.alternatives` is `{ bpm, num, den, phase, grid }`: its grid is `grid_scale` of the tracker's grid with that `num`, `den` and `phase`, and another `phase` (0 to `den` − 1) gives the other ways the grid can lie.

## Measured

On the 19 rendered tracks of the tempo and key try-out (90 s each, 55 to 175 bpm, 16 keys, at 44.1 and 48 kHz), rendered again by [`examples/measure`](examples/measure) byte for byte as the try-out did and analysed through this crate's public API ([results/native.md](results/native.md)):

| | 44.1 kHz | 48 kHz |
|---|---|---|
| Tempo within 4 % | 16 of 19 (within 0.004 bpm) | 14 of 19 (within 0.002 bpm) |
| Misses brought within 4 % by one correction | 3 of 3 (double, by 1/2) | 5 of 5 (3 double, by 1/2; 2 near two thirds, by 3/2) |
| Of those, the correction's own grid within 20 ms over 90 s | 3 of 3 | 4 of 5 (the one read at 11/16 of the tempo needs taps) |
| The same, through the tracker's bar start instead (phase 0) | 3 of 3 | 3 of 5 (105.5 bpm read at two thirds needs phase 1) |
| Grid within 20 ms of every true beat over 90 s | 19 of 19 (worst 14.7 ms) | 18 of 19 |
| First beat is the true first beat | 19 of 19 | 18 of 19 |
| Bar starts right by default | 18 of 19 | 16 of 19 |
| Phase chosen right on simulated misreads | 608 of 608 | 532 of 532 |
| Key exact | 16 of 18 (2 parallel) | 18 of 18 |
| Tempo and key from the first 60 s only: tempo right, grid within 20 ms over 90 s | 16 of 19, 19 of 19 | 16 of 19, 19 of 19 |
| Time per minute of audio, native, median (largest) | 710 ms (732) | 724 ms (799) |
| WebAssembly in node | 1,709 ms (1,757) | 1,827 ms (1,870) |
| Web Worker in headless Chromium 159, decoding included | 1,765 ms (2,569) | 1,892 ms (2,056) |
| Web Worker in headless Firefox 159, decoding included | 2,144 ms (2,549) | 2,315 ms (2,465) |

No figure here moves a grid by looking at the answers. Where the tempo was off, the grid scored is the one that comes with the correction giving the true tempo, in the phase `best_phase` chose from the audio. At 48 kHz the 105.5 bpm track read at two thirds needed phase 1: through the tracker's bar start its grid was 281.4 ms off, with phase 1 within 11.4 ms. For the six halvings it chose phase 0, which held. The simulated misreads start from each track whose own grid held: for each correction with more than one phase, the grids a tracker locked onto the inverse tempo would give, through each neighbouring beat and with each next beat as its bar start; `best_phase` put every one of them back on the beats. With the tempo and the key from the first 60 s of the 90 only, every result was right at least as often as with the whole track (at 48 kHz both tracks read near two thirds came out right; [results/native-max60.md](results/native-max60.md)).

So a 5-minute track takes about 3.6 s natively, 9 s in Chromium's worker and 11 s in Firefox's on this laptop (computed from the medians at 44.1 kHz). Fed the same samples, the WebAssembly build in node gave the same fingerprint, every peak bit for bit, the same tempo, the same corrections with the same phases, and the same key on all 38 renders, and the same grids on 37; on one the first beats differed by 3.7 nanoseconds, and the analyser's confidence numbers by up to 6e-6 ([results/wasm.md](results/wasm.md)). In the browsers each file went through the browser's own decoder first, whose samples differ from the file's 16-bit values divided by 32768 by up to 0.89 of a 16-bit step; so the fingerprints and peaks differ from the native ones, while the tempo was the same and the first beat within 0.0002 ms, and the corrections' phases and the key the same on all 38. Chromium and Firefox gave the same fingerprints as each other on all 38, and a second decode of each file gave the same samples ([results/browser-chromium.md](results/browser-chromium.md), [results/browser-firefox.md](results/browser-firefox.md)). The tempo sweep over every whole tempo from 90 to 160 bpm in two styles missed 2 of 144 at 44.1 kHz and 4 of 144 at 48 kHz; a correction gave each true tempo within 0.010 bpm, and its grid held within 11.4 ms over 90 s (one needed phase 1 and got it; [results/sweep.md](results/sweep.md)). Times were taken on one laptop (AMD Ryzen 7 6800H) while other builds ran.

## How it is verified

- **Proofs:** the Lean 4 files in [`proofs/`](proofs) prove the P-level claims about the mathematical functions. CI rebuilds them with Mathlib, rejects `sorry`, and allows only the standard axioms (`propext`, `Classical.choice`, `Quot.sound`).
- **Implementation:** one Rust implementation, compiled to Python (PyO3) and WebAssembly. The same golden vectors in [`vectors/`](vectors) are checked in all three: Rust and Python on Linux and Windows, WebAssembly on Linux. The peaks, the mono mix and the fingerprint must match exactly; the grid within 1e-12.
- **Measurement:** `cargo run --release --example measure -- render <dir>`, then `eval <dir>` (with `MAX_SECONDS=60` for the limited run) and `sweep`; `node bindings/wasm/bench/measure.mjs <dir>` and `bindings/wasm/bench/browser.mjs` compare the WebAssembly build with the native results, and `bindings/wasm/bench/memory.mjs` measures its memory. These run by hand, not in CI.
- **What the proofs don't cover:** they are about exact real-number mathematics. The Rust code uses 64-bit floating point, so its rounding is checked by the golden-vector tolerances, not by the proofs. The tempo, beats and key come from stratum-dsp and are measured, not proved.

## Limits

- **Rendered tracks only.** Steady tempo, 4/4, clean synthetic drums and harmony. Real music, tempo changes, other metres and MP3 or AAC files were not measured (`analysis:RENDERED-ONLY`).
- **The tracker can lock onto a related tempo.** Slow tracks came out doubled, and some tempos near 105 to 120 bpm at two thirds. Each correction comes with its grid in the phase chosen from the audio, which was right in every case here; that was measured on clean rendered drums only, and the person can still pick another phase (`scaled_at`) or move the grid. One track read at 11/16 is not fixed by any alternative, so the person needs taps. After a correction by 3/2 the bar start is a guess.
- **Key:** a loud, bright bass gave the parallel key twice at 44.1 kHz, with confidence 0.51 and 0.70, so the confidence does not catch it. A track with no harmony still gets a key; its confidence was below `KEY_CONFIDENCE_MIN` (0.3), which was chosen on this set only.
- **Sample rate:** stratum-dsp says it is tuned at 44.1 kHz. A page can decode at 44.1 kHz with an `OfflineAudioContext` of that rate (not tried in every browser).
- **The fingerprint is of the decoded audio.** Another decoder, or another sample rate, gives another fingerprint, and the track is analysed again. The same WAV file gave one fingerprint in Chromium and Firefox and another natively.
- **Memory:** the analyser keeps the mono mix of what it analyses, 4 bytes a frame (53 MB for 5 minutes at 44.1 kHz, computed). stratum-dsp's tempo step needs far more. Measured in node (`bindings/wasm/bench/memory.mjs`), the WebAssembly memory for the tempo of a whole track grew by about 61 MiB a minute up to 3 minutes (61.6 MiB for 1, 183.3 MiB for 3), took a step between 3 and 3.5 minutes (461.7 MiB at 3.5), then grew by about 132 MiB a minute (659.4 MiB for 5, 1,318.4 MiB for 10). At that rate a mix of about 31 minutes would reach WebAssembly's 4 GiB (an estimate, not measured). The whole analysis of 5 minutes, pushed in chunks, took 660 MiB. `with_max_seconds` (`maxSeconds` in the worker) finds the tempo and the key on the start of the track only, and then the memory no longer grows with the track: with 120 s it stayed between 135.4 and 139.2 MiB for tracks of 5 to 60 minutes, and with 60 s at 68.4 MiB (5 minutes) and 70.1 MiB (30 minutes). The value is meant to come from the app's settings for each kind of device. Tracks longer than 90 s, where the grid runs on further past the stretch it was found on, were not measured for accuracy. WebAssembly memory never shrinks, so end the worker after its tracks. On phones this is not measured.
- **Devices:** measured on one laptop only, in node and in headless Chromium and Firefox. No phone and no Safari; there is no iPhone to test on, so iPhone stays not tested.

## Third-party code

The packages contain compiled code of stratum-dsp 2.2.0 (MIT OR Apache-2.0, by HLLMR), rustfft (MIT OR Apache-2.0), twox-hash (MIT), serde (MIT OR Apache-2.0) and mixing-core (Apache-2.0); the Python package also PyO3 (MIT OR Apache-2.0), rust-numpy (BSD-2-Clause) and pythonize (MIT), and the WebAssembly package wasm-bindgen and js-sys (MIT OR Apache-2.0) and serde-wasm-bindgen (MIT). Each one's licence text is in its own crate.

## Cite

If you use this work, please cite it. GitHub's **Cite this repository** button gives APA and BibTeX from [CITATION.cff](CITATION.cff).

## Licence

Code: Apache-2.0 ([LICENSE](LICENSE)). Copyright notices are in [NOTICE](NOTICE).
