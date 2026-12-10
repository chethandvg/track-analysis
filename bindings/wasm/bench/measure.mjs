// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
//
// Runs the WebAssembly build (pkg/node) on the rendered test set and compares every result with
// the native run of `cargo run --release --example measure -- eval <dir>` (results/native.json
// and the raw peaks in target/measure/peaks). From the repository root, after both builds:
//
//   node bindings/wasm/bench/measure.mjs <dir>     # writes results/wasm.json and results/wasm.md
//
// Samples are read as a browser's decoder gives them (16-bit value / 32768) and pushed in chunks
// of 65 536 frames, as worker.mjs does. REPEAT (default 3) timed runs per track; the median is kept.

import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { performance } from "node:perf_hooks";
import { compare, median, nativeResults, summary } from "./compare.mjs";

const lib = createRequire(import.meta.url)("../pkg/node/track_analysis_wasm.js");
const dir = process.argv[2];
if (!dir) throw new Error("usage: node bindings/wasm/bench/measure.mjs <test-set folder>");
const repeat = Number(process.env.REPEAT ?? 3);
const CHUNK = 65536;

/** The mono samples of a 16-bit PCM WAV, as a decoder gives them. */
function readWav(path) {
  const b = readFileSync(path);
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
  for (let p = 12; p + 8 <= b.length; ) {
    const id = b.toString("ascii", p, p + 4);
    const size = v.getUint32(p + 4, true);
    if (id === "data") {
      const x = new Float32Array(size / 2);
      for (let i = 0; i < x.length; i++) x[i] = v.getInt16(p + 8 + 2 * i, true) / 32768;
      return x;
    }
    p += 8 + size + (size % 2);
  }
  throw new Error(`no data chunk in ${path}`);
}

const truth = JSON.parse(readFileSync(join(dir, "truth.json"), "utf8"));
const native = nativeResults();
const rows = [];
for (const [ri, sr] of truth.sample_rates.entries()) {
  for (const e of truth.tracks) {
    const x = readWav(join(dir, e.files[ri]));
    const minutes = x.length / sr / 60;
    const push = [];
    const finish = [];
    let a;
    for (let r = 0; r < Math.max(1, repeat); r++) {
      const t0 = performance.now();
      const an = new lib.Analyzer(sr, 1);
      an.reserve(x.length);
      for (let i = 0; i < x.length; i += CHUNK) an.push(x.subarray(i, i + CHUNK));
      const t1 = performance.now();
      a = an.finish();
      const t2 = performance.now();
      an.free();
      push.push((t1 - t0) / minutes);
      finish.push((t2 - t1) / minutes);
    }
    const same = compare(a, native(e.id, sr));
    rows.push({ id: e.id, sample_rate: sr, bpm: a.tempo?.bpm ?? null, key: a.key?.name ?? null, same, push_ms_per_min: median(push), finish_ms_per_min: median(finish) });
    console.error(`${e.id} at ${sr}: ${JSON.stringify(same)}`);
  }
}
writeFileSync("results/wasm.json", JSON.stringify(rows, null, 1) + "\n");

const time = (set) => {
  const total = set.map((r) => r.push_ms_per_min + r.finish_ms_per_min);
  const p = set.map((r) => r.push_ms_per_min);
  const f = set.map((r) => r.finish_ms_per_min);
  return `ms per audio minute, median (largest): chunks ${median(p).toFixed(0)} (${Math.max(...p).toFixed(0)}), finish ${median(f).toFixed(0)} (${Math.max(...f).toFixed(0)}), total ${median(total).toFixed(0)} (${Math.max(...total).toFixed(0)}).`;
};
const md = `# WebAssembly against native\n\nWritten by \`node bindings/wasm/bench/measure.mjs <dir>\` in node ${process.version}: the WebAssembly build (pkg/node) on the same 38 renders, compared with results/native.json. "Same" means equal: the fingerprint, every peak value bit for bit, the tempo, grid and alternatives and the key (tonic, mode, name) as numbers and text. The analyser's confidence and clarity are given as their largest difference.\n${summary(rows, time)}\n`;
writeFileSync("results/wasm.md", md);
console.log(md);
