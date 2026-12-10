// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
//
// Runs browser.html in a real browser engine: each test track is decoded by the browser's own
// decoder (decodeAudioData at the file's rate) and analysed by worker.mjs in a Web Worker; every
// result is compared with the native run (results/native.json, target/measure/peaks). Needs
// Playwright with its browsers (not a dependency of this package); give its folder in PLAYWRIGHT
// if it is not installed here. From the repository root, after `npm run build` and the native
// measurement:
//
//   PLAYWRIGHT=<path>/node_modules/playwright node bindings/wasm/bench/browser.mjs <chromium|firefox|webkit>
//
// The page is served from the repository root on 127.0.0.1:8881 while the run lasts.

import { readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { extname, join, resolve, sep } from "node:path";
import { compare, median, nativeResults, summary } from "./compare.mjs";

const engine = process.argv[2] ?? "chromium";
const pw = createRequire(import.meta.url)(process.env.PLAYWRIGHT ?? "playwright");
const root = resolve(".");
const PORT = 8881;
const types = { ".html": "text/html", ".mjs": "text/javascript", ".js": "text/javascript", ".wasm": "application/wasm", ".json": "application/json", ".wav": "audio/wav" };

const server = createServer((req, res) => {
  const path = resolve(join(root, decodeURIComponent(new URL(req.url, "http://x").pathname)));
  if (!path.startsWith(root + sep) || !(extname(path) in types)) {
    res.writeHead(404).end();
    return;
  }
  try {
    const body = readFileSync(path);
    res.writeHead(200, { "content-type": types[extname(path)] }).end(body);
  } catch {
    res.writeHead(404).end();
  }
});
await new Promise((ok) => server.listen(PORT, "127.0.0.1", ok));

let browser;
try {
  browser = await pw[engine].launch();
  const page = await browser.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto(`http://127.0.0.1:${PORT}/bindings/wasm/bench/browser.html`);
  await page.waitForFunction(() => document.title === "done", null, { timeout: 10 * 60 * 1000 });
  const results = await page.evaluate(() => window.results);
  const version = browser.version();
  const native = nativeResults();
  const rows = results.map((r) => ({
    id: r.id,
    sample_rate: r.sample_rate,
    decoded_rate: r.decoded_rate,
    error: r.error,
    decode_check: r.decode_check,
    fingerprint: r.analysis?.fingerprint ?? null,
    bpm: r.analysis?.tempo?.bpm ?? null,
    first_beat: r.analysis?.tempo?.grid.first_beat ?? null,
    key: r.analysis?.key?.name ?? null,
    same: r.analysis && compare(r.analysis, native(r.id, r.sample_rate)),
    decode_ms_per_min: r.decode_ms_per_min,
    worker_ms_per_min: r.worker_ms_per_min,
  }));
  const time = (set) => {
    const w = set.map((r) => r.worker_ms_per_min);
    const dc = set.map((r) => r.decode_check).filter(Boolean);
    const exact = dc.filter((c) => c.differing === 0 && c.frames === c.file_frames).length;
    const by32767 = dc.filter((c) => c.differing32767 === 0 && c.frames === c.file_frames).length;
    const stable = dc.filter((c) => c.redecode_differing === 0).length;
    const worst = Math.max(0, ...dc.map((c) => c.max_diff));
    return `${set.filter((r) => r.error).length} errors; decoded samples equal to the file's 16-bit values / 32768 on ${exact} of ${dc.length} tracks (largest difference ${worst.toExponential(2)}, ${(worst * 32768).toFixed(2)} of a 16-bit step), to the values / 32767 (as float32) on ${by32767}; a second decode gave the same samples on ${stable}; decoded at ${[...new Set(set.map((r) => r.decoded_rate))].join(", ")} Hz. Worker round trip, ms per audio minute, median (largest): ${median(w).toFixed(0)} (${Math.max(...w).toFixed(0)}); decoding ${median(set.map((r) => r.decode_ms_per_min)).toFixed(0)}.`;
  };
  const failed = rows.filter((r) => r.error).map((r) => `${r.id} at ${r.sample_rate}: ${r.error}`);
  const md = `# In a browser's Web Worker: ${engine} ${version}\n\nWritten by \`node bindings/wasm/bench/browser.mjs ${engine}\` (headless). Each track decoded by the browser (decodeAudioData at the file's rate), then analysed by worker.mjs in a Web Worker, and compared with results/native.json as in wasm.md. Page errors: ${errors.length ? errors.join("; ") : "none"}. Track errors: ${failed.length ? failed.join("; ") : "none"}.\n${summary(rows, time)}\n`;
  writeFileSync(`results/browser-${engine}.json`, JSON.stringify(rows, null, 1) + "\n");
  writeFileSync(`results/browser-${engine}.md`, md);
  console.log(md);
} finally {
  await browser?.close();
  server.close();
}
