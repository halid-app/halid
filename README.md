# Halid

Cross-platform film negative converter.

See [SPEC.md](SPEC.md) for the product and technical spec. Milestone M0 (the
conversion pipeline, headless) lives in this Cargo workspace. The desktop app
(M1, in progress) is a Tauri shell in `app/` around the React UI in `ui/`.

## Workspace

| Crate | What it does |
|---|---|
| `crates/halid-core` | The pipeline (§8 stages 2–10), film base sampling, auto levels, Lab steps, LUT baking, and the §9.6 data model. Pure computation: no I/O, no UI. |
| `crates/halid-raw` | RAW decoding with [rawler](https://crates.io/crates/rawler) to linear camera RGB (stage 1): superpixel proxies (2×2 Bayer, 3×3 X-Trans), PPG / Markesteijn demosaic at full resolution, the RAW's embedded preview, and its camera and capture time read without decoding. |
| `crates/halid-io` | 16-bit TIFF and 8-bit JPEG writers with embedded ICC profiles (Little CMS); the scan, variant and library files (§9.6) with schema migrations; the half-float proxy files. |
| `crates/halid-state` | The app's rules as a pure state machine: library operations, Lab-mode actions, per-frame undo, the library query. Commands in; events and side effects out (§9.3). |
| `crates/halid-engine` | The app's backend: `halid-state` on its own thread against real files, with autosave (500 ms after the last change, and on close and quit), and import: a folder summed up (frame order, camera, capture window, a flat-field candidate), flat-fields checked, and its frames read with progress. Previews (§9.4): the proxy and thumbnail cache, analysis, and render workers that coalesce to each frame's latest revision. `halid convert` runs it headless. |
| `crates/halid-wasm` | `halid-state` compiled to WebAssembly, for the UI's mock backend. |
| `crates/halid-cli` | Headless batch conversion and the golden-image harness. |
| `app` | The desktop app: a Tauri 2 shell around the React UI in `ui/` (see [ui/README.md](ui/README.md)). It runs the UI on `halid-engine`, and serves its previews to the webview through the `fc://` scheme (§9.4). |

## Building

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

## Converting a roll

A scan of a roll is a folder of RAW files, one frame per file (CR2, CR3, NEF, ARW, RAF,
ORF, RW2, PEF, DNG; see [docs/raw-coverage.md](docs/raw-coverage.md)).

```sh
halid convert <scan-dir> --film c41 --flat flat.NEF --steps f012:d=2,m=-1 --out <dir>
```

It runs the app's own engine headless, so a folder converts as the app
converts it: it's imported (or found in the library), analysed, edited by
the flags and exported by the app's export runner. It writes nothing into
the folder unless `--save` says so. `halid convert --help` lists every
flag, with its default.

- `--film c41|bw`: film type.
- `--flat FILE`: flat-field frame, the scan's setup's from now on.
  Recommended but optional; without it the tool prints a notice and masks
  edge falloff in the level statistics.
- `--steps FRAME:k=v,...`: Lab steps. Keys are `d`, `c`, `m`, `y`, `k` and `s`,
  and the values are absolute step counts. Frames are named `f012`, `12`,
  a file name, or `*` for all. Repeat the flag or separate frames with `;`.
  Signs follow print density: `+d` darker, `+c` more cyan.
- `--levels roll|frame`: roll-wide (default) or per-frame auto levels;
  `--clip-low`, `--clip-high`: the share of pixels clipped at each end.
- `--space srgb|adobergb|prophoto`, `--format tiff|jpeg`, `--quality 1-100`
  (JPEG), `--compression deflate|none` (TIFF), `--size full|proxy` (a quick
  draft from the superpixel decode).
- `--template TEMPLATE`: file names (FR-EXP-04), `{original}` by default.
  Tokens: `{original}`, `{roll}`, `{stock}`, `{scan}`, `{variant}`, `{frame}`,
  `{n}`, `{shotDate}`, `{scanDate}`; numbers take a width (`{frame:02}`), and
  `/` makes a folder. Names are lowercase with underscores (`DSC_0751.NEF`
  exports as `dsc_0751.tif`), and names that clash get `_2`, `_3`.
- `--if-exists keep-both|skip|replace`: a file that's already there is kept
  (the new one gets `_2`, the default), left, or replaced. Never silently.
- `--base-region FRAME:x,y,w,h`: the film base sampled from a region of a
  frame's rebate (full-resolution pixels), for every frame. A region on the
  picture is refused, as in the app (FR-CONV-03).
- `--invert-density`, `--invert-color`: read `--steps` and the readouts the
  other way round (FR-LAB-05). Steps are saved in print density either way.
- `--step-density`, `--step-color`: step sizes.
- Each frame is found on its capture (FR-GEO-01): its corners, inside the
  holder and the rebate, and its film base from the rebate. A frame
  detection was unsure of is logged, to check. `--crop x0,y0,x1,y1` places
  the corners by hand instead (full-resolution pixels, every frame whose
  corners weren't placed yet), and `--rotate FRAME:turns` turns a frame
  (quarter turns clockwise). The crop inside the corners keeps the format's
  aspect (3:2 on 35mm).
- `--straighten FRAME:degrees` (clockwise, ±10), `--perspective auto|off`
  (rectify the frame from its corners, or only turn it), `--k1 v` (the
  lens's distortion) and `--mirrored` (the captures are mirror images of the
  film): the last two go in the scan's setup.
- `--bw-source luminance|r|g|b`: the channel a B&W frame is made from.
  Default: the variant's.
- `--print-gamma`, `--print-n0`, `--print-range`: print-curve overrides for
  tuning, and `--no-outlier-rejection`: every frame pooled into the roll's
  levels. Never saved.
- `--save`: write the scan's state to `<scan>/.halid/` (`scan.json` and the
  variants that changed). Later runs, and the app, read it back. An M0
  `roll.json` is migrated as it's read (and kept as `roll.json.v1`).
- `--variant ID`: the variant to render and save. Default: the roll's pick
  if the scan is in the library, else `default`.
- `--data-dir DIR`: where the library and the state of read-only scan
  folders live (default: the app's data directory).

`halid probe <files>` shows what the decoder sees in RAW files.
`halid golden library --out DIR --rolls 500` writes a library of that many
rolls to try the app at scale: start it with `HALID_DIR=DIR/app`.

To try it without negatives:

```sh
halid golden synth --out /tmp/synth       # 12-frame C-41 roll, X-Trans and B&W rolls, flats
halid convert /tmp/synth/c41-bayer/roll --film c41 --flat /tmp/synth/c41-bayer/flat.dng \
  --steps f012:d=2,m=-1 --out /tmp/synth/out
halid golden synth --capture --out /tmp/captures   # whole captures in their holders, with truth.json
halid convert /tmp/captures/35mm/roll --out /tmp/captures/out
```

The synthetic charts fill their captures, with nothing around them, so
their frames come out whole and marked to check.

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

[docs/performance.md](docs/performance.md) has M1's measurements against
SPEC §11.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md): how changes are made, the commit
message conventions (Conventional Commits), and the git hooks that check them.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

The RAW decoder dependency `rawler` is LGPL-2.1; see
[docs/raw-coverage.md](docs/raw-coverage.md#notes-for-the-pipeline).
