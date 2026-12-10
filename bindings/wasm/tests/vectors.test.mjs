// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
// The shared golden vectors, checked against the WebAssembly build, and the whole-track
// analysis, chunked and in one call, and as the worker module runs it.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { test } from "node:test";
import { checkDir } from "golden-vectors";
import init from "../pkg/web/track_analysis_wasm.js";
import { analyzeChannels, CHUNK_FRAMES } from "../worker.mjs";

const impl = createRequire(import.meta.url)("../pkg/node/track_analysis_wasm.js");

/** Stereo clicks at 120 bpm (a decaying burst every 0.5 s), planar, at 44.1 kHz. */
function clicks(seconds, sr = 44100) {
  const n = seconds * sr;
  const left = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    const k = i % (sr / 2);
    left[i] = k < 400 ? 0.9 * Math.exp(-k / 80) : 0;
  }
  return [left, left.map((v) => 0.5 * v)];
}

function interleave([l, r]) {
  const x = new Float32Array(2 * l.length);
  l.forEach((v, i) => {
    x[2 * i] = v;
    x[2 * i + 1] = r[i];
  });
  return x;
}

test("golden vectors", () => {
  assert.ok(checkDir(new URL("../../../vectors/", import.meta.url), impl) > 0);
});

test("a whole track: one call, chunks and the worker module agree", async () => {
  const ch = clicks(20);
  const x = interleave(ch);
  const whole = impl.analyze(x, 2, 44100);
  assert.ok(whole.peaks.values instanceof Float32Array);
  assert.equal(whole.peaks.values.length, 3 * 2000);
  assert.equal(whole.fingerprint, impl.fingerprint(x, 2, 44100));
  assert.ok(Math.abs(whole.tempo.bpm - 120) < 0.01, `${whole.tempo.bpm}`);
  assert.equal(whole.tempo.grid.bar_beat, 0);
  assert.equal(whole.tempo.alternatives.length, 6);
  assert.equal(whole.frames, 20 * 44100);
  const g = whole.tempo.grid;
  for (const c of whole.tempo.alternatives) {
    assert.ok(c.phase >= 0 && c.phase < c.den);
    assert.deepEqual(c.grid, impl.grid_scale(g.first_beat, g.bpm, g.bar_beat, c.num, c.den, c.phase));
  }

  const a = new impl.Analyzer(44100, 2);
  for (let i = 0; i < x.length; i += 2 * 12345) a.push(x.subarray(i, i + 2 * 12345));
  assert.equal(a.frames, 20 * 44100);
  assert.deepEqual(a.finish(), whole);
  assert.throws(() => a.push(x), /finished/);
  a.free();

  await init({ module_or_path: readFileSync(new URL("../pkg/web/track_analysis_wasm_bg.wasm", import.meta.url)) });
  const seen = [];
  const fromWorker = analyzeChannels(44100, ch, (d) => seen.push(d));
  assert.deepEqual(fromWorker, whole);
  assert.equal(seen.length, Math.ceil((20 * 44100) / CHUNK_FRAMES));
  assert.equal(seen.at(-1), 1);
  assert.throws(() => analyzeChannels(44100, [ch[0], ch[1].subarray(1)]), /same length/);
  // The tempo and the key from the first 15 s only; the peaks and the fingerprint of all 20 s.
  const part = analyzeChannels(44100, ch, undefined, 15);
  assert.equal(part.fingerprint, whole.fingerprint);
  assert.ok(Math.abs(part.tempo.bpm - 120) < 0.5, `${part.tempo.bpm}`);
  assert.throws(() => new impl.Analyzer(44100, 2, undefined, 0), /seconds/);
});

test("whole numbers are checked and errors throw", () => {
  const x = new Float32Array(8);
  assert.throws(() => impl.band_peaks(x, 2.5, 44100, 100), /channels must be a whole number/);
  assert.throws(() => impl.fingerprint(x, 2, -1), /sr must be a whole number/);
  assert.throws(() => impl.grid_scale(0, 120, 0, 1.5, 1), /num must be a whole number/);
  assert.throws(() => impl.grid_new(0, 120, 0.5), /bar_beat must be a whole number/);
  assert.throws(() => impl.key_name(12, false), /tonic/);
  assert.throws(() => new impl.Analyzer(4000, 1), /8000/);
  assert.deepEqual(impl.grid_new(-0.2, 120, 0), { first_beat: 0.3, bpm: 120, bar_beat: 3 });
  assert.throws(() => impl.analyze_tempo(new Float32Array(44100), 44100), /refused/);
  assert.equal(impl.analyze(new Float32Array(44100), 1, 44100).tempo, null);
});
