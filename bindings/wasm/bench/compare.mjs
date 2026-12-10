// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
//
// What measure.mjs and browser.mjs share: reading the native results and comparing an analysis
// with them. The decisions (fingerprint, every peak, the tempo, the grid, the alternatives and
// the key) must be equal; the analyser's confidence and clarity are compared by their largest
// difference, because WebAssembly's maths library (exp, log) differs from the native one in the
// last bits.

import { readFileSync } from "node:fs";

export const median = (v) => {
  const s = [...v].sort((a, b) => a - b);
  const n = s.length;
  return n % 2 ? s[(n - 1) / 2] : (s[n / 2 - 1] + s[n / 2]) / 2;
};

/** The native analyses (results/native.json), by track id and sample rate. */
export function nativeResults() {
  const rows = JSON.parse(readFileSync("results/native.json", "utf8"));
  return (id, sr) => {
    const n = rows.find((r) => r.id === id && r.sample_rate === sr).analysis;
    const peaks = new Float32Array(readFileSync(`target/measure/peaks/${id}_${sr}.f32`).buffer.slice(0));
    return { ...n, peaks: { ...n.peaks, values: peaks } };
  };
}

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** How analysis `a` compares with the native analysis `n`. */
export function compare(a, n) {
  const values = a.peaks.values;
  const { values: _a, ...pa } = a.peaks;
  const { values: _n, ...pn } = n.peaks;
  const decision = (t) => t && { bpm: t.bpm, grid: t.grid, alternatives: t.alternatives };
  const key = (k) => k && { tonic: k.tonic, minor: k.minor, name: k.name };
  const scores = (x) => [x.tempo?.confidence, x.key?.confidence, x.key?.clarity];
  const sa = scores(a);
  const sn = scores(n);
  const both = a.tempo && n.tempo;
  // The choices that do not depend on the last bits of a time: each correction's ratio, phase,
  // grid tempo and bar beat.
  const choices = (t) => t?.alternatives.map((c) => [c.bpm, c.num, c.den, c.phase, c.grid.bpm, c.grid.bar_beat]);
  return {
    bpm_diff: both ? Math.abs(a.tempo.bpm - n.tempo.bpm) : null,
    first_beat_ms_diff: both ? 1000 * Math.abs(a.tempo.grid.first_beat - n.tempo.grid.first_beat) : null,
    phases: same(choices(a.tempo), choices(n.tempo)),
    fingerprint: a.fingerprint === n.fingerprint,
    peaks: same(pa, pn) && values.length === n.peaks.values.length && n.peaks.values.every((v, i) => Object.is(v, Math.fround(values[i]))),
    tempo: same(decision(a.tempo), decision(n.tempo)),
    key: same(key(a.key), key(n.key)),
    confidence_diff: Math.max(0, ...sn.map((v, i) => (v == null || sa[i] == null ? (v === sa[i] ? 0 : Infinity) : Math.abs(v - sa[i])))),
  };
}

/** One summary line per sample rate. */
export function summary(rows, time) {
  let md = "";
  for (const sr of [...new Set(rows.map((r) => r.sample_rate))]) {
    const set = rows.filter((r) => r.sample_rate === sr);
    const count = (k) => set.filter((r) => r.same?.[k]).length;
    const diff = Math.max(...set.map((r) => r.same?.confidence_diff ?? Infinity));
    const largest = (k) => Math.max(0, ...set.map((r) => r.same?.[k] ?? 0));
    md += `\n- ${sr} Hz, ${set.length} tracks: same as native: fingerprint ${count("fingerprint")}, every peak ${count("peaks")}, tempo, grid and alternatives ${count("tempo")}, the corrections' phases ${count("phases")}, key ${count("key")}; largest difference in the tempo ${largest("bpm_diff").toPrecision(2)} bpm, in the first beat ${largest("first_beat_ms_diff").toPrecision(2)} ms, in a confidence or clarity ${diff.toExponential(1)}. ${time(set)}`;
  }
  return md;
}
