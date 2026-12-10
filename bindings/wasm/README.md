# Track analysis: WebAssembly bindings

WebAssembly build of [track-analysis](https://github.com/chethandvg/track-analysis) for browsers and Node. Function names match the Rust crate. WebAssembly has its own maths library, so results that use exp, log or sin can differ from the native build in the last bit; CI checks every result against the shared golden vectors within their tolerances. Fed the same samples, on the 38 renders of the test set the fingerprint, every peak, the tempo, the alternatives with their phases and the key were the same as native; on one track the first beats differed by 3.7 nanoseconds and the analyser's confidence numbers in the last bits.

```bash
npm install @chethandvg/track-analysis
```

In Node the package is ready as soon as it is loaded, with `require` or with `import`:

```js
const lib = require("@chethandvg/track-analysis");
console.log(lib.version()); // "0.1.0"
```

The `/web` build is for browsers. It is an ES module that fetches its `.wasm` file from beside itself, so wait for its default export once before calling anything. The bare name below needs a bundler or an import map; a page can also import the file by its path, `pkg/web/track_analysis_wasm.js`. A bundler that builds for browsers gets this build for the package's bare name too.

```js
import init, * as lib from "@chethandvg/track-analysis/web";

await init();
console.log(lib.version()); // "0.1.0"
```

If your bundler does not copy the `.wasm` file for you, import it by its path, `@chethandvg/track-analysis/pkg/web/track_analysis_wasm_bg.wasm`, and hand its address to the default export: `await init({ module_or_path: url })`.

Both builds come with TypeScript declarations.

## A whole track in a Web Worker

`worker.mjs` (also exported as `@chethandvg/track-analysis/worker`) analyses one decoded track off the page's thread. The page decodes, because `decodeAudioData` is not available in a worker, and sends the channels; the worker answers with `{ id, progress }` while it works, then `{ id, result }` or `{ id, error }`. The result is the object of `analyze`, its peak values a `Float32Array` that is transferred back.

```js
const worker = new Worker("/node_modules/@chethandvg/track-analysis/worker.mjs", { type: "module" });
const buffer = await new OfflineAudioContext(1, 1, 44100).decodeAudioData(await file.arrayBuffer());
const channels = Array.from({ length: buffer.numberOfChannels }, (_, c) => buffer.getChannelData(c).slice());
worker.postMessage({ id: 1, sampleRate: buffer.sampleRate, channels, maxSeconds: 120 }, channels.map((c) => c.buffer));
worker.onmessage = (e) => e.data.result && console.log(e.data.result.tempo, e.data.result.key);
```

Its `analyzeChannels(sampleRate, channels, onProgress, maxSeconds)` does the work and can be called directly once the module is initialised. WebAssembly memory never shrinks, and the tempo step needs a lot of it: measured in node with `bench/memory.mjs`, 660 MiB for a whole 5-minute track pushed in chunks, growing by about 132 MiB for each further minute. `maxSeconds` (optional; `new Analyzer(sr, channels, pointsPerSecond, maxSeconds)` underneath) finds the tempo and the key on that much of the start of the track only: with 120 the module stayed between 135 and 139 MiB for tracks of 5 to 60 minutes. Take the value from the device's settings, and end the worker once its tracks are done. Tried in headless Chromium and Firefox on a laptop (`bench/browser.mjs`); not tried with a bundler, on a phone or in Safari.

## Building from source

These steps are for a clone of the repository, in `bindings/wasm`; the installed package holds only the two builds and the worker.

```bash
npm install
npm run build   # pkg/web for browsers, pkg/node for Node
npm test
```

Building needs Rust with the `wasm32-unknown-unknown` target and the `wasm-bindgen` CLI at the version pinned in `Cargo.toml`. `bench/measure.mjs` and `bench/browser.mjs` compare this build with the native measurement (see the main README).
