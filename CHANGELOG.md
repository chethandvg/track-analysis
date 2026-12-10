# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-10

### Added

- Waveform peaks per band (`band_peaks`, `PeakMeter`) from mixing-core's three-band split of the mono mix (`mono_mix`), 100 points a second by default.
- Tempo (`analyze_tempo`) from stratum-dsp 2.2.0's `analyze_bpm`, with the half, double, 2/3, 3/2, 3/4 and 4/3 tempos as alternatives (`tempo_alternatives`); in a track's analysis each alternative comes with its grid and the phase that grid goes through (`Correction`).
- Beat grid (`Grid`) in one form (first beat in the first period, bar beat 0 to 3), with shift, scale (halve, double) through any beat (`scaled_at`), "this beat starts a bar" and a fit to taps; `best_phase` chooses from the band peaks' onsets (`Peaks::onsets`) the beat a corrected grid goes through, so that a grid corrected after a misread by two thirds lies on the beats.
- `Analyzer::with_max_seconds` (Python `max_seconds`, JavaScript `maxSeconds`): the tempo and the key from the start of the track only, so that their memory does not grow with the track's length.
- Key (`analyze_key`) from stratum-dsp's `analyze_key`, with its confidence and a short name (`key_name`).
- A fingerprint of the decoded audio (`fingerprint`, `Fingerprinter`): XXH64 of the 16-bit samples, the sample rate, the channel count and the length.
- Everything at once, fed in chunks (`Analyzer`, `analyze`); Python and WebAssembly bindings, and `worker.mjs`, a Web Worker for a decoded track.
- Lean proofs of the grid's one form, the scaling rule, the exact tap fit and the tempo ratios; golden vectors shared by the three builds; the measurement on the rendered test set (`examples/measure`, `results/`).
