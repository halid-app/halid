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

**In the engine** (`cargo run --release -p halid-engine --example perf -- <RAW>`:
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

**Criterion benchmarks** (`cargo bench -p halid-engine --bench preview`):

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

1. **Proxy files are uncompressed** (`halid_io::proxy`, version 3). zlib at its
   fastest level took 44 ms for a detail proxy and saved 18%: the samples
   carry the sensor's noise. A roll's cache grows from about 400 to 470 MB.
2. **The film base is sampled on the detail proxy's size** (a quarter of the
   pixels), as a cropped frame's already was.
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
cargo run --release -p halid-engine --example perf -- path/to/24mp.NEF

# Criterion, synthetic or real
cargo bench -p halid-engine --bench preview
FC_BENCH_RAW=path/to/24mp.NEF cargo bench -p halid-engine --bench preview -- import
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
cargo run --release -p halid-engine --example perf -- path/to/24mp.NEF
cd ui && cargo build --release -p halid-cli && pnpm run app:build:e2e
FC_PERF_RAW=path/to/24mp.NEF pnpm run e2e:app:edit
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
cargo build --release -p halid-cli && pnpm run app:build:e2e
FC_E2E_MAX_DRAW_MS=20 pnpm exec wdio run e2e-app/wdio.conf.ts --spec e2e-app/gpu.e2e.ts
```

CI runs the same test with a 250 ms bound: its Linux runner draws with
Mesa's software renderer.

# M2 library at scale (NFR-PERF-08, #46)

**Question.** Does a library of 500 rolls open in under a second, and
scroll at 60 fps in both views?

**Answer.** Yes. It opens on its first screen of thumbnails in 0.53–0.6 s
from launch. Both layouts keep the display's 60 Hz: the strips layout drops no
frames, the sleeves layout about one in 200.

Measured on 2026-10-03 on the Apple M5 Pro above, in the real app (the
`e2e` build, WKWebView, release), on a library made by
`halid golden library --rolls 500`: 500 rolls (35mm, half-frame, 6×6 and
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
  them, a fling through the strips layout ran at 49 fps.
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
cargo build --release -p halid-cli && pnpm run app:build:e2e
pnpm run e2e:app:library
# Or try it: halid golden library --out /tmp/lib500, then run the app
# with HALID_DIR=/tmp/lib500/app. The browser build: /?rolls=500.
```

# M3 export (NFR-PERF-05, NFR-MEM-01, #116)

**Question.** With the app's runner, and previews running alongside:
- Does a 24 MP frame export in under 2 s (NFR-PERF-05)?
- Does exporting 60 MP files stay under 3 GB (NFR-MEM-01)?
- Does Edit stay quick while an export runs (FR-EXP-05, NFR-PERF-01 and -02)?

**Answer.** Yes, after two changes:
- Frames are now counted at the memory they really take. Large frames are therefore written one at a time, which is as fast and takes half the memory.
- TIFFs are compressed at Deflate level 1: film scans come out the same size as at level 6, in 60% of the time.

A 24 MP frame takes 0.17 s on this machine and 0.30 s on eight threads. The export peaks at 2.0–2.7 GB, 60 MP files included. One thing is still open: in the app, on eight threads, the keys during an export varied too much between runs to give a number (below).

## Results

Measured on 2026-10-11 on the Apple M5 Pro above (15 cores, 24 GB, macOS 26.7), with release builds and the default settings (16-bit TIFF, Deflate, Adobe RGB, full size). The rolls are 36 frames, in the page cache, made from:
- the test roll's Panasonic GX9 RW2 files: 20 MP camera scans of colour negatives, so with real grain;
- synthetic DNGs from `halid golden synth`: 6000×4000 Bayer and X-Trans, and 9504×6336 (60 MP) Bayer, with 24 frames of those.

"8 threads" is `RAYON_NUM_THREADS=8`, M1's stand-in. The export runner now follows it too. An M1's cores are about 1.7× slower again (M1 section above).

**NFR-PERF-05**, the whole export divided by its frames (`halid-engine`'s `export` example):

| Roll | 15 cores | 8 threads | An M1, estimated |
|---|---|---|---|
| GX9, 20 MP | 0.18 s | 0.30 s | 0.5 s |
| Bayer, 24 MP | 0.17 s | 0.30 s | 0.5 s |
| X-Trans, 24 MP | 0.44 s | 0.74 s | 1.3 s |
| Bayer, 60 MP | 0.41 s | 0.65 s | 1.1 s |

In the app (`e2e-app/export.perf.ts`, from `Ctrl E` to the finished export's toast), the GX9 roll exported in 5.9 s, 0.16 s a frame; on 8 threads it took 9.2 s, 0.26 s a frame. Criterion's `export_24mp/end_to_end` takes 192 ms, of which `tiff_deflate` is 48 ms (they were 490 ms and 349 ms at level 6).

**NFR-MEM-01:** the app's peak memory footprint while it exports, with Edit's keys asking for previews at the same time.

| Roll | Before the export | During the export |
|---|---|---|
| GX9, 20 MP | 1.05–1.19 GB | 1.55–2.16 GB |
| Bayer, 24 MP | 0.94–1.11 GB | 2.00–2.14 GB |
| Bayer, 60 MP, 24 frames | 1.41 GB | 2.62 GB; 2.73 GB on 8 threads |

Before the change, two 24 MP frames were written at once, and the export reached 3.1–3.2 GB.

**Edit while exporting** (FR-EXP-05), p95 of a keypress on frame 7, about eight keys a second, for as long as the export ran:

| | GX9, 15 cores | GX9, 8 threads | 24 MP, 15 cores | 24 MP, 8 threads | 60 MP, 15 cores | 60 MP, 8 threads |
|---|---|---|---|---|---|---|
| To the tile's JPEG (NFR-PERF-01: 50 ms) | 16.5 ms | 8.1 ms | 21.3 ms | 13.1 ms | 39.5 ms | 12.0 ms |
| To the detail's JPEG (NFR-PERF-02: 100 ms) | 37.6 ms | 21.4 ms | 41.2 ms | 36.3 ms | 85.8 ms | 66.1 ms |

In the app (on the GX9 roll, from the key event to the image on screen, CPU previews):
- **15 cores:** three runs. The tile came at p95 30 ms and the detail at p95 29–32 ms.
- **8 threads:** four runs that disagreed:
  - p50 was 11–13 ms in the first two, with p95 67–204 ms: one burst of about six keys at 170–200 ms each, in the middle of the export.
  - The third run was slow throughout: p50 103 ms and p95 216 ms, and its export took about 24 s instead of 9.
  - The fourth hung on a probe that's now fixed, and gave no numbers.

  When the whole app slows like that, the export included, the test window being in the background on a desktop in use is the likely cause. The engine's numbers above, for the same work without the webview, are 8–21 ms. This is to be checked again on an M1-class machine with the window in front, in #119. M4 found the cause: macOS napped the app in the background, and on 8 threads its keys now come at p95 20–22 ms in every run (M4 Edit, below).

## What changed

**The runner counts a frame at 44 bytes per sensor pixel, measured, instead of 27.**

| 24 MP Bayer, 36 frames (Deflate 6) | Frames at once | A frame | First file | Added by the export |
|---|---|---|---|---|
| 15 cores | 1 | 0.40 s | 0.43 s | 1.0 GB |
| 15 cores | 2 | 0.40 s | 0.84 s | 2.1 GB |
| 15 cores | 3 (the old default) | 0.42 s | 0.84 s | 2.1 GB |
| 8 threads | 1 | 0.76 s | 0.76 s | 1.05 GB |
| 8 threads | 2 (the old default) | 0.77 s | 1.51 s | 2.1 GB |

- Each frame already uses the whole export pool, so a second frame at once only adds memory, and makes the first file later.
- JPEG is the exception, because its encoder runs on one thread: three 24 MP frames at once wrote 0.16 s a frame instead of 0.23 s, but added 3 GB.
- Within the budget's 1.5 GB, frames over 18 MP are now written one at a time, those up to 18 MP two at a time, and those up to 12 MP three at a time, as the cores allow.
- The rule is still one frame per four cores at most (`export::Sizing`). It now comes from rayon's thread count, so `RAYON_NUM_THREADS` sizes exports as it sizes previews.

**Deflate level 1.** On 8 threads, each roll's time a frame and its size a frame:

| Level | GX9 (real grain) | X-Trans (synthetic) | Bayer (synthetic) |
|---|---|---|---|
| 6 (before) | 0.45 s, 66.4 MB | 1.24 s, 30.4 MB | 0.75 s, 23.6 MB |
| 3 | 0.43 s, 66.4 MB | 0.75 s, 31.3 MB | — |
| 2 | 0.40 s, 66.4 MB | 0.67 s, 33.4 MB | 0.27 s, 26.6 MB |
| 1 (now) | 0.26 s, 65.9 MB | 0.67 s, 43.8 MB | 0.27 s, 36.8 MB |

- Grain makes 16-bit samples nearly incompressible, so on a real roll every level writes the same size, and level 1 takes 60% of level 6's time (0.17 s instead of 0.27 s on 15 cores).
- The smooth synthetic frames do grow at level 1. A smooth, grainless frame is the case where level 2 would be the better choice.

## X-Trans: one Markesteijn pass

Criterion's `xtrans_24mp`, decoding a 24 MP X-Trans DNG at full resolution:

| | 15 cores | 8 threads |
|---|---|---|
| 1 pass | 314 ms | 416 ms |
| 3 passes | 778 ms | 1084 ms |

Three passes would add about 0.67 s a frame on 8 threads. On an M1 that's about 1.1 s more, so an X-Trans frame would take about 2.4 s, over the target. Exports keep one pass, like the previews.

## The import

At M3 the import, not the export, was the app's peak: 2.9–3.8 GB on a 36-frame roll of 20–24 MP files, and 5.0–6.7 GB on 24 frames of 60 MP. The analysis decoded as many frames at once as there are threads, and kept every frame's proxies until the roll was analysed.

M4 fixed it (#133), in two parts.
- **A memory budget for decoding** (`halid-engine/src/budget.rs`): 1 GB, each RAW decode counted at four times its file's size. It covers the analysis's decodes, and the import's listing of files that have no embedded preview, which decoded them all at once too. Only plain threads wait on it, so the analysis reads its frames on threads of its own; a rayon thread that waited could deadlock with the decode's own parallel work.
- **Only each frame's proxies' key and meta are kept** through the analysis. The images are in the disk cache, which the later steps read back.

Measured on the M5 Pro, with `/usr/bin/time -l`'s peak memory footprint:

| Roll | M3 | M4 |
|---|---|---|
| 36 × 24 MP, the import (`--import`) | 3.4–3.8 GB, 2.6 s | **1.62–1.64 GB**, 2.5–2.7 s |
| 24 × 60 MP, the import | 7.1 GB, 4.7–5.7 s | **2.04–2.20 GB**, 3.2–3.4 s |
| 24 × 60 MP X-Trans; B&W | | 1.31 GB; 2.24 GB |
| 36 × 24 MP on 8 threads | | 1.57 GB, 3.0 s |
| 36 × 24 MP, import then export with keys | | 1.70–1.75 GB |
| 24 × 60 MP, import then export with keys | | 2.33–3.13 GB (five runs; median 2.48) |
| 24 × 60 MP, the export alone (`--dir`, the import from the cache) | 2.5–2.7 GB | 2.59–2.71 GB |

The whole 60 MP session's worst run was over NFR-MEM-01 by 0.13 GB: the export on top of what a fresh import leaves in the previews' memory (#198).

**RAW files are read whole, not memory-mapped** (#425). rawler maps a file, and a read that fails under a map (a network drive that drops, a file cut short) raises SIGBUS, which ends the app. A failed read is now an error: the frame can't be read, and the rest go on. The map read no less: rawler asks the kernel to read all of it ahead, so a decode, and each look at a file's metadata or embedded preview, read the whole file either way (`mincore` on cold copies of 20 RW2 and DNG files: 100% each). What changes is memory: the file is on the heap while rawler reads it, where a map's pages were the system's to drop. The looks ran on every thread at once with no budget, so they now take the decodes' budget at the file's size. Without it, the 60 MP import below peaked at 2.57–3.08 GB.

Measured on 2026-11-24, M5 Pro, with other builds running (load average 60–80), so the times varied too much to compare:

| The import (`--import`) | Mapped | Read whole, looks in the budget |
|---|---|---|
| 36 × 20 MP RW2 | 1.72–2.13 GB (four runs) | 2.21–2.35 GB (two) |
| 36 × 60 MP synthetic DNG | 1.73–1.94 GB (four runs) | 2.01–2.09 GB (two) |

Not measured: a network drive. A look at a file there now waits for the whole of it; under a map it waited only for the pages it read, while the kernel read the rest ahead.

**The renders kept for the views now keep to a budget** (#198): 192 MiB, the least recently used going first, and a tile that went is rendered again when it's asked for. Measured again on 2026-10-21, same machine and roll, the session peaked at 2.36–2.85 GB in ten runs with the budget (median 2.64), and at 2.29–3.22 GB in five runs without it (median 2.81, one over 3 GB). The runs vary a lot, so this doesn't show the budget is what keeps the session under 3 GB: in this session the renders are 24 tiles, a few MB. None of the ten runs went over.

The preview cache on disk keeps to a 4 GB budget, the least recently used going first. At start, what an older cache version left or never finished goes, with the thumbnails of scans no longer in the library, and a frame keeps its latest four thumbnails. A scan removed from the library takes its proxies and thumbnails with it (#172).

## Reproducing

```sh
# Synthetic rolls (each also has an X-Trans and a B&W roll)
cargo run --release -p halid-cli -- golden synth --out /tmp/synth24 --width 6000 --height 4000 --frames 6
cargo run --release -p halid-cli -- golden synth --out /tmp/synth60 --width 9504 --height 6336 --frames 4

# The engine: 36 frames made from a RAW file or a folder's (only read), keys while exporting
cargo build --release -p halid-engine --example export
target/release/examples/export /tmp/synth24/c41-bayer/roll 36 --keys
RAYON_NUM_THREADS=8 target/release/examples/export path/to/raw/folder 36 --keys
# Tuning: --workers N, --threads N, --budget-mb N; --jpeg

# Peak memory of the whole run, the import included
/usr/bin/time -l target/release/examples/export /tmp/synth60/c41-bayer/roll 24 --keys
# The import's alone
/usr/bin/time -l target/release/examples/export /tmp/synth60/c41-bayer/roll 24 --import
# The export's alone: the first run fills a kept cache, the second's import reads it
target/release/examples/export /tmp/synth60/c41-bayer/roll 24 --import --dir /tmp/keep60
/usr/bin/time -l target/release/examples/export /tmp/synth60/c41-bayer/roll 24 --keys --dir /tmp/keep60

# Criterion, also in CI's benchmark report
cargo bench -p halid-cli --bench export

# The app
pnpm --dir ui run app:build:e2e
FC_PERF_RAW=path/to/raw pnpm --dir ui run e2e:app:export
```

The export's own peak above comes from sampling `footprint -p <pid>` (macOS) every 50 ms or so. It is the largest sample between the export's start and its end, which the example prints, after a second's pause that lets the import's memory go back.

# M4 Edit (NFR-PERF-02, #84)

**Question.** At M3, geometry changes in Edit measured slower than at M2, the GPU's crop commit at p95 297–448 ms (#84). Does every change in Edit show at full detail within 100 ms (p95), on the GPU and the CPU?

**Answer.** Yes: every kind of change at p95 46 ms or less. Measured properly, M3 was already within the target but for the GPU's straighten (p95 120–128 ms): most of #84's numbers were the test's. The test now measures an app that isn't napping, and a crop commit that is one. The GPU's straighten got under the target when colour densities started going to the GPU as RGBA.

Measured on 2026-10-21 on the M5 Pro (macOS 26.7), release builds, with `e2e-app/edit.perf.ts`, on 36 copies of a 20 MP Panasonic GX9 RW2 (5184×3888, a scan of a C-41 negative), in the page cache. Each change is timed from the key event in the page to the changed frame on screen at full detail, as M2 timed it: 20 of each, on frame 16. M3 is main at M3's end (a26b012), with the test's two fixes below; two runs. M4 is this piece's build; two runs before it, with a request trace compiled in, gave p95s of 49 ms at most.

| Change | GPU, M3 | GPU, M4 | CPU, M3 | CPU, M4 |
|---|---|---|---|---|
| A step | 7–8 / 10–11 ms | 6 / 10 ms | 18–19 / 21 ms | 17 / 26 ms |
| A level lock | 7–8 / 11–12 ms | 6 / 9 ms | 17–18 / 22 ms | 17 / 20 ms |
| The fine-tune | 7–8 / 11–13 ms | 7 / 10 ms | 18 / 21 ms | 18 / 23 ms |
| Straighten | 31–37 / **120–128 ms** | 17 / 21 ms | 38–39 / 42–50 ms | 34 / 36 ms |
| Perspective | 15–16 / 33–45 ms | 12 / 16 ms | 40 / 46–47 ms | 36 / 40 ms |
| A crop commit | 45–48 / 53–57 ms | 36 / 39 ms | 45–46 / 51–55 ms | 42 / 46 ms |
| A paste | 8 / 10 ms | 7 / 8 ms | 17–18 / 20–21 ms | 18 / 20 ms |

p50 / p95. The import's converted thumbnails were on screen at 2.00–2.06 s at M3, and at 1.66 s at M4.

**In the engine** (`examples/perf.rs`, the same RW2, to the detail's JPEG without the webview, p50 / p95): a step 19.7 / 20.7 ms, a level lock 13.2 / 14.0, the fine-tune 13.2 / 14.0, a crop commit 16.1 / 26.4, straighten 16.1 / 22.8, perspective 15.9 / 20.9, a paste 10.2 / 12.2. The import, analysis and every tile take 1.65 s.

## What was wrong

- **The test ran a napping app.** In the background, macOS naps an app: its timers are put off, and its threads run at background priority. The test's window is rarely in front, so its numbers varied three or four times between runs of the same code (#84: "the CPU's step went from 22 ms to 111 ms"). The engine's example at background priority (`taskpolicy -b`) gives the slow runs' numbers: straighten 127 / 208 ms, against 16 / 23. The real-app tests now start the app with `-NSAppSleepDisabled YES` on macOS. An export left running behind another app slows the same way: #201.
- **The crop commit wasn't one.** The test's `press()` dropped Alt, so the crop step's Alt+← was a plain ←, which moves the box: a box at the frame's edge stayed put, and ↵ closed crop mode with nothing to commit (M3's CPU "crop commit" was 3 ms). When crop mode hadn't opened, ↵ accepted the frame instead. The step now waits for crop mode, and for its box to move.
- **RGB float textures cost 36 ms.** Metal has no RGB float texture, so WebKit converts every RGB32F upload to RGBA first, in its GPU process, and the page waits for it at its next synchronous call (the framebuffer check, a read-back). Timed in the app's webview, a 33 MB sharp density takes 36 ms as RGB32F and 7 ms as RGBA32F. Colour densities now carry a fourth channel, unused (the formats' version 2). The GPU's straighten at M3 was most likely its slow keys landing on such an upload, fit's sharp density arriving: with RGBA it's at p95 21 ms.

## Tried, and dropped

**Uploading a sharp density in bands**, between frames, to keep a key from waiting for it. The calls return at once either way, and the GPU process does the work later: in bands it took 49 ms instead of 36. A build with it gave the GPU's perspective a p50 of 45 ms; without it, and with RGBA, it's 12.

## Also changed

- **fc:// had answered one request at a time,** since its requests moved from a thread each to two pools earlier in M4 (#173). Each pool thread took its next job in a `while let` whose scrutinee held the queue's lock, and on edition 2021 that guard lives through the loop's body. It was never released: it's fixed in the PR that made the pools, with a test that two jobs run at once.
- **A view's request goes first.** While a detail, a before, a mode's view, or the GPU's density or look is being made for a view, each worker's next task waits for it, for up to 250 ms. A mode's view asked for at a revision the frame has moved on from isn't rendered: crop mode, closed by its commit. Neither has a number of its own here.

**Still open:** a geometry change on one frame renders the whole roll again (#202). Its re-analysis moves the roll's levels a little, about 20 ms after the change, and every frame gets a new revision: the frame on show's detail is made twice, and 35 other tiles and thumbnails are rendered again. It's inside the target, but it's most of the engine's work while a frame is straightened.

## Edit while exporting

M3 left this open: on 8 threads, in the app, keys during an export gave p95s from 67 to 216 ms. It was the nap. With the app as it is in front (`e2e-app/export.perf.ts`, the same RW2 roll, CPU previews, about eight keys a second for as long as the export ran):

| | 15 cores | 8 threads, three runs |
|---|---|---|
| The export, 36 frames | 6.29 s, 0.17 s a frame | 10.23–10.43 s, 0.28–0.29 s a frame |
| A key → its tile on screen (NFR-PERF-01: 50 ms) | p95 32 ms | p95 15–16 ms |
| A key → its detail on screen (NFR-PERF-02: 100 ms) | p95 39 ms | p95 20–22 ms |

The keys are quicker on 8 threads, likely because the export then leaves the machine's other seven cores free. In the engine (`examples/export.rs --keys`, 8 threads, two runs), a key's tile JPEG came at p95 9.3–9.4 ms and its detail at p95 24.9–25.8 ms (M3: 8.1 and 21.4 ms).

Since #317 the frame at fit on the CPU is one picture at its own size, and the tile and the detail under it keep their revision, so this test waited for a detail that never came and gave no numbers (#539). It now times what `edit.perf.ts` times: a key → the frame on top at the key's revision. On 2026-11-26, 15 cores, with other builds running (load average 17), two runs: the export took 8.70 s and 12.76 s, and a key → the frame on screen came at p95 54 ms and 111 ms (p50 30 and 45 ms, 56 and 86 keys).

## Behind another window (#201)

**Question.** Does an export or an import left running behind another app take as long as one in front? Since #220 the app holds an activity (`NSProcessInfo`, `app/src/nap.rs`) while the engine works, and ends it with the work.

**Answer.** Yes, and an idle app still naps. Without the activity, macOS napped the app, and the same export took 4–38 times as long.

Measured on 2026-11-24, M5 Pro, the e2e build as a bundle opened through Launch Services (`open -n -g -a Halid.app`), as users run it. A roll of 36 copies of a 20 MP RW2 (Fotos 2), imported, then the window minimized with another app in front, and left idle until macOS napped the app (its threads at priority 4 in `ps -M`, after about 30 s). Then the whole roll exported at full resolution (TIFF, the defaults), timed from the command to the 36th file; or, in a fresh app napped the same way, the import, timed to the roll analysed. "No activity" is a scratch build that skips the hold. Other builds ran on the machine meanwhile (load average 6–63).

| | Export, 36 frames | Import, to analysed | Napped |
|---|---|---|---|
| As if in front (`-NSAppSleepDisabled YES`) | 8.67 s; 22.34 s at load 16 | 4.17 s | never |
| Behind, with the activity (the app) | 8.79 s, 10.99 s | 2.15 s, 2.33 s | while idle; not while it worked; again 8 s after |
| Behind, no activity | 43.64 s; 336 s as the load rose to 63 | 11.53 s, 12.23 s | throughout |

**The real-app tests can't show it.** They start the app as a bare binary (`target/e2e/release/halid-app`), and macOS didn't nap that one: minimized, behind another app and idle for 150 s, its threads stayed at priority 31, and an export took 9.05 s without the activity. Only the bundle opened through Launch Services napped, as the installed app does.

## Reproducing

```sh
cargo run --release -p halid-engine --example perf -- path/to/raw
RAYON_NUM_THREADS=8 target/release/examples/export path/to/raw 36 --keys
cd ui && cargo build --release -p halid-cli && pnpm run app:build:e2e
FC_PERF_RAW=path/to/raw pnpm run e2e:app:edit
RAYON_NUM_THREADS=8 FC_PERF_RAW=path/to/raw pnpm run e2e:app:export
```

Behind another window: build the e2e app as a bundle (`tauri build --bundles app --features e2e --config app/tauri.e2e.conf.json`, `CARGO_TARGET_DIR=target/e2e`), open it with `open -n -g -a target/e2e/release/bundle/macos/Halid.app --env HALID_DIR=… --env TAURI_WEBDRIVER_PORT=…`, and drive it with `webdriverio`'s `remote()` on that port: the `dispatch` commands of `e2e-app/app.ts`, `minimizeWindow()`, then wait until `ps -M -p <pid>` shows its threads at priority 4 before the export.

# M4 sharp previews (#315)

Every view now asks for its frame at the device pixels it covers, made with a
Lanczos-3 window from the smallest source that has them, and previews go to
the webview as stored PNGs (SPEC §9.4). Measured on an M5 Pro (2× Retina), on
a busy desktop: a benchmark moved by up to 30% between runs of the same code,
so only differences larger than that are read as such.

## Benchmarks

`cargo bench -p halid-engine --bench preview`, `main` at 460beef and then this
change, back to back:

| Benchmark | Before | After |
|---|---|---|
| `tile_preview`: a keypress's tile and its encoding | 7.1 ms | 4.4 ms |
| `detail_preview` | 40.8 ms | 24.6 ms |
| `crop/crop_commit` | 9.8 ms | 7.0 ms |
| `region/region_100` | 7.6 ms | 6.4 ms |
| `import/import_6_frames` | 369 ms | 382 ms |
| `region/sharp_fit`: fit's sharp density, 2100 × 1400 | 42.8 ms | 141 ms |
| `region/sized_strip`: a frame at Review's Strip size, from its detail proxy | | 15.6 ms |

- **Quicker:** a stored PNG costs about a copy (0.7 ms for a tile, 3 ms for
  2108 × 1405) where a quality-90 JPEG took 3–8 ms and 21–33 ms.
- **Slower: fit's sharp density.** The window weighs about 80 source pixels
  for each output pixel at the 1.4× footprint here, where a bilinear sample
  read 4. On the regions' two threads, the sharp picture at fit comes about
  100 ms later after the frame settles; nothing a keypress waits on changed.
- The import makes its thumbnails as views of 360 px, a few milliseconds
  each.
- `prepare/warped`, the bilinear stage 3 exports use, is unchanged: the
  minimum of 25 runs on two threads was 15.8 ms on `main` and on this branch.
  An earlier build of it took 19.7 ms: with a second caller, the bilinear
  sampler was no longer inlined into the export's loop. It's
  `#[inline(always)]` now.

## The app

`e2e-app/edit.perf.ts` on a roll of 36 copies of a GX9 RW2 (20 MP), CPU and
GPU previews, the same as M4 Edit's; p95s before and after:

| | Before | After |
|---|---|---|
| A step → its tile on screen (NFR-PERF-01) | 11 ms | 9–14 ms |
| The next strip's frames on screen (NFR-PERF-03) | 3 ms | 2–15 ms |
| The next strip at its own size | | p50 218–263 ms, max 1.0–1.2 s |
| Every change in Edit, GPU (NFR-PERF-02) | 39 ms at most (crop commit) | 39–56 ms at most, eight runs (crop commit) |
| Every change in Edit, CPU | 32 ms at most | 23–51 ms at most, eight runs |

The test steps a strip 150 ms after the last one has loaded, faster than the
next strip's own sizes are fetched ahead when they need the RAW decoded
(this window's Strip needs 1% more than the detail proxy has). At a person's
pace they're there at once: on the same roll, stepping every 0.85 s, each
strip was whole 2–18 ms after the key.

## Reproducing

```sh
cargo bench -p halid-engine --bench preview
cd ui && pnpm run app:build:e2e
FC_PERF_RAW=path/to/raw pnpm run e2e:app:edit
```

# M4 a correction at fit on the CPU (#317)

With GPU previews off, Edit's whole frame is now one picture at its own size,
drawn again after a correction from the stage-5 density the engine kept, where
the last revision's full-resolution tiles stayed over it until a new set came
(SPEC §9.4). Measured on an M5 Pro (2× Retina) against #315's branch at
05d1994, base and change back to back.

## Benchmarks

`cargo bench -p halid-engine --bench preview -- region/fit_correction`, which
asks for the frame at 2100 × 1400 again with its density kept, or on the base
made again from the decoded frame; two runs each:

| Benchmark | Before | After |
|---|---|---|
| `region/fit_correction` | 191–287 ms | 21–45 ms |

## The app

`e2e-app/edit.perf.ts` on 36 copies of a GX9 RW2 (20 MP), two runs each; p95s
on the CPU:

| | Before | After |
|---|---|---|
| A step → the frame on screen (NFR-PERF-01) | 316–323 ms | 36–39 ms |
| A step | 327–328 ms | 38–40 ms |
| Level lock | 327–328 ms | 35–41 ms |
| Fine-tune | 325–328 ms | 39 ms |
| Straighten | 321–325 ms | 35–41 ms |
| Perspective | 321–326 ms | 35–36 ms |
| Crop commit | 41–43 ms | 40–45 ms |
| Paste | 20–21 ms | 36 ms |

The GPU's numbers and the next strip's didn't move.

- **The test now times what's on top:** the full-resolution tiles, else the
  frame at its own size, else the detail. Before, it timed the tile and the
  detail, which at fit on a 2× screen lay under the last set of tiles: the
  CPU's numbers in #315's section above are for pictures that didn't show.
- **Straighten and perspective** step back and forth between two
  geometries. Before, the set of tiles made for the one stepped back to came
  up again, of an older revision, so the test waited for the next set. Now a
  new geometry shows the detail, then the frame at its own size.
- **Paste** shows the frame at its own size now (33 ms p50). Before, no tiles
  lay on top after it, so the test timed the detail, which has fewer pixels
  (17 ms p50).
