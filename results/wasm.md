# WebAssembly against native

Written by `node bindings/wasm/bench/measure.mjs <dir>` in node v24.19.0: the WebAssembly build (pkg/node) on the same 38 renders, compared with results/native.json. "Same" means equal: the fingerprint, every peak value bit for bit, the tempo, grid and alternatives and the key (tonic, mode, name) as numbers and text. The analyser's confidence and clarity are given as their largest difference.

- 44100 Hz, 19 tracks: same as native: fingerprint 19, every peak 19, tempo, grid and alternatives 19, the corrections' phases 19, key 19; largest difference in the tempo 0.0 bpm, in the first beat 0.0 ms, in a confidence or clarity 4.5e-6. ms per audio minute, median (largest): chunks 49 (51), finish 1660 (1708), total 1709 (1757).
- 48000 Hz, 19 tracks: same as native: fingerprint 19, every peak 19, tempo, grid and alternatives 18, the corrections' phases 19, key 19; largest difference in the tempo 0.0 bpm, in the first beat 0.0000037 ms, in a confidence or clarity 5.8e-6. ms per audio minute, median (largest): chunks 53 (55), finish 1774 (1816), total 1827 (1870).
