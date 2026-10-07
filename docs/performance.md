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

# M2 performance (SPEC §11, #48)

**Question.** On the finished milestone, with detection at import, a
second renderer and every new kind of change in Edit, are the targets
still met?

**Answer.** Yes, all of them. Every kind of change in Edit shows at full
detail within 73 ms (p95) on 24 MP files, against 100 ms: a crop commit
on the GPU is the slowest. M1's targets hold with the same margins as in
M1.

Measured on 2026-10-03 on the Apple M5 Pro above (macOS 26.7), release
builds, on the roll M1 used: 36 copies of the CC0 Nikon Z 6 NEF from
raw.pixls.us (`DSC_0751.NEF`, 6048×4024), in the page cache.

| Target | | Result |
|---|---|---|
| NFR-PERF-01: a keypress to its tile on screen | p95 < 50 ms | **p95 23 ms** (the app, CPU previews) |
| NFR-PERF-02: every kind of change in Edit, at full detail | p95 < 100 ms | **p95 11–73 ms** (below) |
| NFR-PERF-03: Review's next strip on screen | < 100 ms | **4 ms** |
| NFR-PERF-04: the import's embedded previews | < 1 s | **0.28 s** (the engine) |
| NFR-PERF-04: import and roll-wide auto correction | < 10 s | **2.2 s** in the engine, every frame found on its capture at 1.7–2.0 s; the converted thumbnails on screen at **2.7 s** in the app |
| NFR-PERF-07: a correction keypress drawn by the GPU | p95 < 20 ms | **p95 12 ms** (below, and #43's section) |
| NFR-PERF-08: 500 rolls open, and scroll at 60 fps | < 1 s, 60 fps | **0.53–0.6 s**, 60 fps (#46's section) |

## Every change in Edit (NFR-PERF-02)

**In the app** (`e2e-app/edit.perf.ts`): from the key event in the page to
the changed frame on screen at full detail. On the GPU, until the draw of
its new revision is handed to the browser (`fc-drawn`); on the CPU, until
its new detail JPEG is decoded. 20 of each, on frame 7.

| Change | GPU p50 | GPU p95 | CPU p50 | CPU p95 |
|---|---|---|---|---|
| A step | 9 ms | 12 ms | 29 ms | 32 ms |
| A level lock | 10 ms | 12 ms | 29 ms | 33 ms |
| The fine-tune | 11 ms | 13 ms | 29 ms | 34 ms |
| Straighten | 50 ms | 51 ms | 49 ms | 57 ms |
| Perspective | 27 ms | 41 ms | 50 ms | 58 ms |
| A crop commit | 41 ms | 73 ms | 30 ms | 58 ms |
| A paste | 8 ms | 11 ms | 28 ms | 32 ms |

**In the engine** (`examples/perf.rs`): from the command to the detail's
JPEG, without the webview, 40 of each (300 for the step).

| Change | p50 | p95 | max |
|---|---|---|---|
| A step | 27.5 ms | 28.5 ms | 47.0 ms |
| A level lock | 18.5 ms | 19.2 ms | 23.3 ms |
| The fine-tune | 18.5 ms | 19.4 ms | 19.8 ms |
| A crop commit | 23.0 ms | 34.9 ms | 37.6 ms |
| Straighten | 22.5 ms | 31.9 ms | 33.4 ms |
| Perspective | 21.1 ms | 28.3 ms | 36.6 ms |
| A paste | 13.0 ms | 13.6 ms | 13.9 ms |

- **Geometry costs the most.** A crop, straighten and perspective run
  stages 3–5 again on the detail proxy. On the CPU, stages 6–10 and the
  JPEG follow; on the GPU, the new density comes over before the draw,
  which is why a crop is slower there than on the CPU.
- **The rest only change the look,** which the GPU draws without the CPU.
- **Measured from the key in the page,** a crop commit (`↵`) first closes
  crop mode, whose frame view is the CPU's; the timer waits for the
  committed revision, not that redraw.

## M1's targets again

Detection now runs at import, on every frame's detail proxy (`detect`
benchmark: 70 ms a frame, in parallel). In the engine, the import reads
every frame in 1.7–1.9 s, finds them all on their captures within 60 ms
more, and has every tile at 2.15–2.3 s (M1: 2.10 s). The folder summary
(280 ms) and the embedded previews (278 ms) are as in M1. In the app, the
import's first screen of converted thumbnails is up 2.7 s after the
command, which includes WebDriver's polling.

## Benchmarks added

| Benchmark | Result |
|---|---|
| `detect/frame/2560x1707`: frame detection on a 35mm capture's detail proxy | 70 ms |
| `region/region_100`: a 512 px piece of a 24 MP frame at full resolution | 5.5 ms |

`prepare/warped/2560x1707` (stage 3 with perspective, straighten and k1)
and `crop/crop_commit` came with #36 and #41. CI reports every benchmark,
as in M1.

## Reproducing

```sh
cargo run --release -p fc-engine --example perf -- path/to/24mp.NEF
cd ui && cargo build --release -p fc-cli && npm run app:build:e2e
FC_PERF_RAW=path/to/24mp.NEF npm run e2e:app:edit
```

# M2 GPU previews (NFR-PERF-07, #43)

**Question.** In GPU preview mode, does a correction keypress update the
frame in Edit in under 20 ms (p95)? And are the GPU's frames the CPU's?

**Answer.** Yes on both. A keypress is drawn in 9 ms at p95 on 20 MP
frames, and the GPU's frames are within ΔE2000 0.24 (mean) and 1.12 (max)
of the CPU's, against SPEC §12's 0.5 and 2.0.

Measured on 2026-10-03 on the Apple M5 Pro above, in the real app (the
`e2e` build, WKWebView), from a key event dispatched in the page to the
frame's draw handed to the GPU (`fc-drawn`), which the browser shows at
its next paint. 104 keypresses, D up and down:

| Roll | Detail density | p50 | p95 | max |
|---|---|---|---|---|
| The fixture roll (36 synthetic 1200×800 frames) | 600×400 | 12 ms | 16–17 ms | 27 ms |
| Seven 20 MP Panasonic GX9 RW2 captures of 35mm frames | 1102×735 | 6 ms | 9 ms | 14 ms |

The fixture roll is slower because its tiles are still rendering on the
CPU while the keys are pressed. The CPU path took 37 ms (p95) to the detail
on screen in M1: the JPEG's encoding, its trip over the protocol and its
decoding are what the GPU path skips. A keypress still renders the tile on
the CPU, for Review and for the histogram and clipping statistics (§9.4).

The self-test's draw of a 1600×1067 frame takes 1.4 ms (ANGLE on Metal, in
Chrome).

**Parity** (`e2e-app/gpu.e2e.ts`, SPEC §12): 510 renders, the fixture
roll's 36 frames at step 0 and at D, C, M, Y and S ±40 and K ±10, and six
frames of a B&W variant at step 0 and D, S and K at their limits. Worst
mean ΔE2000 0.236, worst max 0.816 (frame 33 at K −10). One GX9 frame:
mean 0.26, max 1.12.

## Reproducing

```sh
cd ui
cargo build --release -p fc-cli && npm run app:build:e2e
FC_E2E_MAX_DRAW_MS=20 npx wdio run e2e-app/wdio.conf.ts --spec e2e-app/gpu.e2e.ts
```

CI runs the same test with a 250 ms bound: its Linux runner draws with
Mesa's software renderer.

# M2 library at scale (NFR-PERF-08, #46)

**Question.** Does a library of 500 rolls open in under a second, and
scroll at 60 fps in both views?

**Answer.** Yes. It opens on its first screen of thumbnails in 0.53–0.6 s
from launch. Both views keep the display's 60 Hz: the strips view drops no
frames, the sleeves view about one in 200.

Measured on 2026-10-03 on the Apple M5 Pro above, in the real app (the
`e2e` build, WKWebView, release), on a library made by
`fc-cli golden library --rolls 500`: 500 rolls (35mm, half-frame, 6×6 and
6×7), 17,258 frames, every one with its cached thumbnail; 438 scans online
and 62 offline.

**Opening** (`e2e-app/library.perf.ts`): from launching the app to every
thumbnail on its first screen loaded, polled through WebDriver, so an upper
bound. Nine launches: 533 to 595 ms. One launch in 15 while this was built
took 30 s; it hasn't happened again.

**Scrolling**: the library moved a fixed distance at every animation frame,
from the top, timing each frame. A frame late by half a refresh or more
counts as dropped.

| View | Pace | fps | Frame p95 | Worst frame | Dropped |
|---|---|---|---|---|---|
| Strips | 30 px a frame (1,800 px/s) | 60.0 | 18 ms | 19 ms | 0 of 599 |
| Strips | 150 px a frame (a fling) | 60.1 | 18 ms | 22 ms | 0 of 299 |
| Sleeves | 30 px a frame | 59.5 | 18 ms | 63 ms | 3 of 599 |
| Sleeves | 150 px a frame | 60.1 | 18 ms | 19 ms | 0 of 299 |

What makes it hold:

- **Only what's near the screen is drawn**: the rows on screen and a
  screen's worth either side. One layout model
  (`ui/src/domain/libraryLayout.ts`) places every roll, and the rows draw
  themselves with its measures, so keys can scroll to rolls that aren't
  drawn yet. The browser build's Playwright test scrolls through 500 rolls
  with never more than 1,500 frames in the DOM, of the library's 17,048.
- **A strip isn't a scroller of its own.** Each strip still scrolls
  sideways (by `h` `l`, a sideways swipe or Shift and the wheel), but in
  WebKit every scrollable strip costs a layer as it comes into view: with
  them, a fling through the strips view ran at 49 fps.
- **Thumbnails are cached by look** (`cache/thumbs`), so the library opens
  without the RAW files, offline scans too. A frame's embedded preview is
  fetched only for a thumbnail that isn't there yet, not alongside every
  one. Rows that come into view during a fling draw neutral frames until
  the list settles, and thumbnails decode off the main thread.
- **A change costs the same however large the library is.** Saves name the
  document, and the shell takes its content from the core when it writes
  it (SPEC §9.3): before, every change to the library carried all of it,
  and the browser build's start-up with 500 rolls moved 576 MB of JSON
  (3.8 s; now 1.1 s).

## Reproducing

```sh
cd ui
cargo build --release -p fc-cli && npm run app:build:e2e
npm run e2e:app:library
# Or try it: fc-cli golden library --out /tmp/lib500, then run the app
# with FILM_CONVERTER_DIR=/tmp/lib500/app. The browser build: /?rolls=500.
```
