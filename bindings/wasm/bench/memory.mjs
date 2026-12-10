// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
//
// How large the WebAssembly memory grows when `minutes` of mono audio at 44.1 kHz (a test-set
// track repeated) are analysed. WebAssembly memory grows and never shrinks, so this is the
// run's high-water mark. Each run starts a fresh module. From the repository root:
//
//   node bindings/wasm/bench/memory.mjs <test-set folder> <tempo|key|analyze|worker> <minutes> [max seconds]
//
// tempo, key and analyze pass the whole buffer in one call (it is copied into the module).
// worker pushes it in chunks as worker.mjs does; with [max seconds] the tempo and the key are
// found on that much of the start only (the Analyzer's max_seconds).

import { readFileSync } from "node:fs";
import { join } from "node:path";
import init, * as lib from "../pkg/web/track_analysis_wasm.js";
import { analyzeChannels } from "../worker.mjs";

const [dir, part, minutesArg, maxArg] = process.argv.slice(2);
const parts = ["tempo", "key", "analyze", "worker"];
if (!dir || !parts.includes(part)) {
  throw new Error("usage: node bindings/wasm/bench/memory.mjs <dir> <tempo|key|analyze|worker> <minutes> [max seconds]");
}
const exports = await init({ module_or_path: readFileSync(new URL("../pkg/web/track_analysis_wasm_bg.wasm", import.meta.url)) });

const b = readFileSync(join(dir, "tracks/44100/t10_house_124_Am.wav"));
const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
let x;
for (let p = 12; p + 8 <= b.length; ) {
  const size = v.getUint32(p + 4, true);
  if (b.toString("ascii", p, p + 4) === "data") {
    x = new Float32Array(size / 2);
    for (let i = 0; i < x.length; i++) x[i] = v.getInt16(p + 8 + 2 * i, true) / 32768;
    break;
  }
  p += 8 + size + (size % 2);
}
const minutes = Number(minutesArg ?? 5);
const maxSeconds = maxArg === undefined ? undefined : Number(maxArg);
const mono = new Float32Array(Math.round(minutes * 60 * 44100));
for (let i = 0; i < mono.length; i += x.length) mono.set(x.subarray(0, Math.min(x.length, mono.length - i)), i);
const run = {
  tempo: () => lib.analyze_tempo(mono, 44100),
  key: () => lib.analyze_key(mono, 44100),
  analyze: () => lib.analyze(mono, 1, 44100).tempo,
  worker: () => analyzeChannels(44100, [mono], undefined, maxSeconds).tempo,
};
const found = run[part]();
const limit = maxSeconds === undefined ? "" : `, tempo and key on the first ${maxSeconds} s`;
const what = part === "key" ? found?.name : found?.bpm?.toFixed(3);
console.log(`${part}, ${minutes} min of mono at 44.1 kHz${limit}: WebAssembly memory ${(exports.memory.buffer.byteLength / 1048576).toFixed(1)} MiB (found ${what})`);
