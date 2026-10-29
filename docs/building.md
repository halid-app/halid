# Building Halid

How to build the app and the `halid` command line tool from source, and run the tests. [CONTRIBUTING.md](../CONTRIBUTING.md) says how changes are made; [SPEC.md](../SPEC.md) is the product and technical spec.

## Build

Requires Rust 1.90 or newer and a C compiler. `lcms2` links a system
Little CMS through `pkg-config` when available, and otherwise builds its
vendored copy.

```sh
cargo build --release
```

The desktop app also needs Node 22 and the system webview's development
files: none on macOS and Windows, and WebKitGTK on Linux (on Debian and
Ubuntu, `libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev`). In a
browser the UI runs on a mock backend, the core compiled to WebAssembly, so
Rust also needs that target. Run it from `ui/`:

```sh
rustup target add wasm32-unknown-unknown
cd ui && npm ci
npm run app:dev     # the app in a native window, with hot reload
npm run app:build   # a release build and installers in target/release/bundle/
```

The app keeps its library in the user's data directory. To try it without
touching that, set `HALID_DIR` to another directory: the library and
config files go there instead.

## The workspace

| Crate | What it does |
|---|---|
| `crates/halid-core` | The pipeline (§8 stages 2–10), film base sampling, auto levels, Lab steps, LUT baking, and the §9.6 data model. Pure computation: no I/O, no UI. |
| `crates/halid-raw` | RAW decoding with [rawler](https://crates.io/crates/rawler) to linear camera RGB (stage 1): superpixel proxies (2×2 Bayer, 3×3 X-Trans), PPG / Markesteijn demosaic at full resolution, the RAW's embedded preview, and its camera and capture time read without decoding. |
| `crates/halid-io` | 16-bit TIFF and 8-bit JPEG writers with embedded ICC profiles (Little CMS); the scan, variant and library files (§9.6) with schema migrations; the half-float proxy files. |
| `crates/halid-state` | The app's rules as a pure state machine: library operations, Lab-mode actions, per-frame undo, the library query. Commands in; events and side effects out (§9.3). |
| `crates/halid-engine` | The app's backend: `halid-state` on its own thread against real files, with autosave (500 ms after the last change, and on close and quit), and import: a folder summed up (frame order, camera, capture window, a flat-field candidate), flat-fields checked, and its frames read with progress. Previews (§9.4): the proxy and thumbnail cache, analysis, and render workers that coalesce to each frame's latest revision. `halid convert` runs it headless. |
| `crates/halid-wasm` | `halid-state` compiled to WebAssembly, for the UI's mock backend. |
| `crates/halid-cli` | Headless batch conversion ([cli.md](cli.md)) and the golden-image harness. |
| `app` | The desktop app: a Tauri 2 shell around the React UI in `ui/` (see [ui/README.md](../ui/README.md)). It runs the UI on `halid-engine`, and serves its previews to the webview through the `fc://` scheme (§9.4). |

## Tests and benchmarks

```sh
cargo test --workspace                           # unit, synthetic, CLI and golden tests
cargo run --release -p halid-cli -- golden check    # golden cases (see tests/golden/README.md)
FC_RAW_SAMPLES=<dir> cargo test --release -p halid-raw --test decode real_samples -- --nocapture
cargo bench -p halid-core --bench pipeline          # tile/detail/24 MP stages 6-10
cargo bench -p halid-engine --bench preview         # a keypress's tile and detail, an import
FC_BENCH_RAW=<24MP raw> cargo bench -p halid-cli --bench export
cargo run --release -p halid-engine --example perf -- <24MP raw>   # M1's targets on a 36-frame roll
cd ui && npm run e2e         # the UI's keyboard tests in Chrome, on the mock backend
cargo build --release -p halid-cli && cd ui && npm run app:build:e2e && npm run e2e:app   # the real app (SPEC §12)
```

[performance.md](performance.md) has M1's measurements against
SPEC §11.
