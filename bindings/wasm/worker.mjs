// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
//
// A Web Worker that analyses one decoded track with the WebAssembly build, off the page's
// thread. Browsers decode on the page (decodeAudioData is not available in a worker), so the
// page sends the decoded channels:
//
//   const worker = new Worker(new URL("@chethandvg/track-analysis/worker", import.meta.url), { type: "module" });
//   const channels = Array.from({ length: buffer.numberOfChannels }, (_, c) => buffer.getChannelData(c).slice());
//   worker.postMessage({ id: 1, sampleRate: buffer.sampleRate, channels, maxSeconds }, channels.map((c) => c.buffer));
//   worker.onmessage = (e) => { /* { id, progress } while it works, then { id, result } or { id, error } */ };
//
// The result is the object of `analyze`: fingerprint, peaks (values as a Float32Array, which is
// transferred back), tempo with grid and alternatives (each with its own grid), and key. Its
// peaks and fingerprint are computed as the chunks go in; the tempo and the key at the end.
//
// Memory: WebAssembly memory grows and never shrinks, and the tempo step needs the most. Measured
// in node (bench/memory.mjs, analysis:WASM-MEMORY), it grows with the length of the audio it is
// given. `maxSeconds` (optional) finds the tempo and the key on that much of the start of the
// track only, so the memory hardly grows with the track (only the peaks do, 1.2 kB a second);
// the peaks and the fingerprint still cover all of it. Take it from the device's settings, and
// end the worker (`worker.terminate()`) once its tracks are done.

import init, { Analyzer } from "./pkg/web/track_analysis_wasm.js";

/** Frames handed to the analysis at a time. */
export const CHUNK_FRAMES = 65536;

/**
 * Analyses planar channel data (one Float32Array per channel, as `AudioBuffer.getChannelData`
 * gives) at `sampleRate`. The module must be initialised (the default export of the web
 * build). `onProgress(done)` is called after each chunk with the share done, 0 to 1. With
 * `maxSeconds`, the tempo and the key are found on that much of the start of the track only.
 */
export function analyzeChannels(sampleRate, channels, onProgress, maxSeconds) {
  const c = channels.length;
  const n = c > 0 ? channels[0].length : 0;
  if (c === 0 || channels.some((ch) => ch.length !== n)) {
    throw new Error("channels must be one or more Float32Arrays of the same length");
  }
  const a = new Analyzer(sampleRate, c, undefined, maxSeconds);
  try {
    a.reserve(n);
    const buf = new Float32Array(CHUNK_FRAMES * c);
    for (let start = 0; start < n; start += CHUNK_FRAMES) {
      const len = Math.min(CHUNK_FRAMES, n - start);
      const chunk = buf.subarray(0, len * c);
      if (c === 1) {
        chunk.set(channels[0].subarray(start, start + len));
      } else {
        for (let ch = 0; ch < c; ch++) {
          const src = channels[ch];
          for (let i = 0, j = ch; i < len; i++, j += c) chunk[j] = src[start + i];
        }
      }
      a.push(chunk);
      onProgress?.((start + len) / n);
    }
    return a.finish();
  } finally {
    a.free();
  }
}

// Inside a worker: answer each message with progress, then the result or an error.
if (typeof WorkerGlobalScope !== "undefined" && self instanceof WorkerGlobalScope) {
  const ready = init();
  self.onmessage = async (e) => {
    const { id, sampleRate, channels, maxSeconds } = e.data;
    try {
      await ready;
      let shown = 0;
      const result = analyzeChannels(
        sampleRate,
        channels,
        (done) => {
          if (done - shown >= 0.1 || done === 1) {
            shown = done;
            self.postMessage({ id, progress: done });
          }
        },
        maxSeconds,
      );
      self.postMessage({ id, result }, [result.peaks.values.buffer]);
    } catch (err) {
      self.postMessage({ id, error: String(err?.message ?? err) });
    }
  };
}
