# M1 performance (SPEC §11, #16)

**Question.** Does M1 meet NFR-PERF-01, -03 and -04 on 24 MP RAW files?

**Answer.** Yes, with a wide margin on every target, after four changes
(below). The slowest result is the import, at 2.2 s against 10 s.

## Results

Measured on 2026-10-01 on an Apple M5 Pro (15 cores, 24 GB, macOS 26.7),
release builds, Rust 1.98. The roll is 36 copies of one CC0 24 MP RAW file
from [raw.pixls.us](https://raw.pixls.us): a Nikon Z 6 lossless NEF
(`DSC_0751.NEF`, 6048×4024, 26 MB). Each copy is decoded on its own; the
files are in the page cache, as they are moments after copying a card.

**In the app** (the macOS release build, timed in the window by a temporary
probe, to the image decoded and on screen):

| | Target | Result |
|---|---|---|
| NFR-PERF-04: the import's 36 embedded previews on screen | < 1 s | **0.32 s** |
| NFR-PERF-04: import and roll-wide auto correction (every frame read, the roll analysed) | < 10 s | **1.8 s**; the 36 converted thumbnails on screen at 2.15 s |
| NFR-PERF-01: Edit, a correction key to the new tile on screen, 300 keypresses | p95 < 50 ms | **p95 20 ms** (p50 19, max 52) |
| NFR-PERF-02: the same, to the detail on screen | p95 < 100 ms | **p95 37 ms** (p50 36, max 53) |
| NFR-PERF-03: Review, the next strip on screen | < 100 ms | **3–7 ms** |

The keypress times include up to a display frame (8 ms at 120 Hz) from
polling with `requestAnimationFrame`.

**In the engine** (`cargo run --release -p fc-engine --example perf -- <RAW>`:
to the JPEG, without the webview):

| | Nikon Z 6 NEF | Sony A7 III ARW | Z 6, 8 threads |
|---|---|---|---|
| Folder summary (36 files) | 278 ms | 126 ms | 342 ms |
| 36 embedded previews | 267 ms | 88 ms | 402 ms |
| Every frame read | 1.76 s | 1.45 s | 2.05 s |
| Import, analysis and every tile | 2.10 s | 1.82 s | 2.35 s |
| Keypress → tile JPEG, p95 | 9.7 ms | 12.9 ms | 9.4 ms |
| Keypress → detail JPEG, p95 | 26.7 ms | 39.9 ms | 27.2 ms |

The A7 III file is `_DSC0009.ARW` (6000×4000, 26 MB), from the same site.
"8 threads" (`RAYON_NUM_THREADS=8`) stands in for an M1's eight cores. An
M1's cores are also slower, roughly 1.7× on this work, which would put its
import at about 4 s and a keypress tile under 20 ms in the engine: still
inside every target.

**Criterion benchmarks** (`cargo bench -p fc-engine --bench preview`):

| | Result |
|---|---|
| `tile_preview` (1024×683: stages 6–10, statistics, JPEG) | 6.5 ms |
| `detail_preview` (2560×1707) | 35 ms |
| `import_6_frames`, synthetic 6000×4000 DNG | 231 ms |
| `import_6_frames`, `FC_BENCH_RAW` = the Z 6 NEF | 422 ms |

## What changed

Measured first, then in the issue's order of levers; the first three below
are the "fewer things per frame" kind, the fourth is ordering.

Before, the same roll in the engine: 36 embedded previews in **1.34 s**
(over the target), every frame read in 3.05 s, import with tiles 3.47 s,
keypress tile p95 18.8 ms.

Each frame's import alone takes about 240 ms: decode 108 ms, base sample
38 ms, proxy writes 68 ms, the rest downsampling. Under the import's
parallel load each step ran about 3× slower (half of this machine's cores
are efficiency cores, and the work is memory-bound), so cutting work per
frame paid off more than more threads would have.

1. **Proxy files are uncompressed** (`fc_io::proxy`, version 3). zlib at its
   fastest level took 44 ms for a detail proxy and saved 18%: the samples
   carry the sensor's noise. A roll's cache grows from about 400 to 470 MB.
2. **The film base is sampled on the detail proxy's size** (a quarter of the
   pixels), as a cropped frame's already was. The CLI samples the same
   image, so the app and the CLI still give identical bases
   (`tests/app_parity.rs`).
3. **Embedded previews come first.** An analysis makes the embedded
   previews of the frames it reads for the first time, all of them, before
   any proxy takes the cores; the protocol waits for one being made
   instead of decoding it again. Before, the 36 previews competed with the
   decodes for the cores.
4. **An import reuses the folder's summary** from the step before, when its
   files are the same, instead of reading every file's metadata again.

Not needed: a faster JPEG encoder, parallel stages 9–10, or rendering only
what is on screen. Every tile of the open scan is already rendered when it
opens, which is what makes the next strip immediate (NFR-PERF-03).

## Benchmarks in CI

SPEC §12 asked CI to fail on a benchmark regression of more than 10%.
`.github/workflows/bench.yml` runs the benchmarks on pushes to main (kept as
main's baseline), on pull requests that change a benchmark, and by hand. It
compares with main's last run, and also runs the same code twice (A/A) to
measure the runner's own noise.

On this laptop, an A/A run of the same code already differs by up to 10%
(median 5%; the import's confidence interval reaches 13%), from thermal
state alone.

On a GitHub runner (`ubuntu-latest`, #27's run), the A/A comparison:

| Benchmark | Same code, second run |
|---|---|
| `tile_1024/lut_bake` | +0.2% |
| `tile_1024/stages_6_10_u8` | **−15.1%** (−19.5% to −10.5%) |
| `tile_1024/stages_6_10_u16` | −1.9% |
| `detail_2560/lut_bake` | −0.4% |
| `detail_2560/stages_6_10_u8` | −0.2% |
| `detail_2560/stages_6_10_u16` | +0.2% |
| `prepare/stages_3_5/1024x683` | +0.4% |
| `prepare/stages_3_5/6000x4000` | +0.1% |
| `full_24mp/stages_6_10_u16` | −0.1% |
| `tile_preview` | +0.0% |
| `detail_preview` | −1.2% |
| `import/import_6_frames` | +0.2% |

Most benchmarks repeat within half a percent there, but one moved by 15% on
the same code, with criterion calling it significant: a 10% gate would have
failed that run by chance. So CI reports the comparison with main and does
not fail on it (SPEC §12). A gate needs a dedicated runner, or a change
confirmed by a second run, and it can come with one. The runner is also
about 9× slower than the machine above (`tile_preview` 56.8 ms, the
synthetic import 2.4 s): its numbers are for comparing runs, not targets.

## Reproducing

```sh
# The engine: a 36-frame roll of one RAW file
cargo run --release -p fc-engine --example perf -- path/to/24mp.NEF

# Criterion, synthetic or real
cargo bench -p fc-engine --bench preview
FC_BENCH_RAW=path/to/24mp.NEF cargo bench -p fc-engine --bench preview -- import
```

The app's numbers come from a temporary probe that isn't committed: it
drops the folder on the window, walks the import, presses `Q`/`A` 300 times
in Edit and moves strips in Review, timing each change until the image has
loaded. #17's real-app tests check the same latencies in CI, with
thresholds sized for its runners.
