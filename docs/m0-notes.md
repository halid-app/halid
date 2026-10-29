# M0 notes: spec decisions and open items

Decisions made where SPEC.md is silent, ambiguous or in conflict. Each one
is marked `// SPEC:` in the code (search for it). None of them changes a
stated requirement; they fill gaps with the smallest reasonable choice.

## Conflicts that need an owner decision

1. **Roll-level robustness (FR-LVL-01 vs §12), prototype in place.**
   FR-LVL-01 defines roll levels as percentiles of one pooled histogram, and
   §12 requires them to move less than a threshold when an extreme outlier
   is added. Plain pooling fails for an overexposed snow scene: 5% of its
   pixels are above every other highlight, and that moves Hi by 12% of the
   range, about 2.7 D steps. M0 now leaves outlier frames out of the roll
   statistics by default (`halid_core::levels::OutlierRejection`). Each frame's
   own levels are compared with the roll median. A frame more than
   3 × 1.4826 × MAD **and** at least 0.05 density (one D step) *outward* on
   a tail is dropped from that tail's pool, but it is still rendered with
   the roll levels. Rolls with fewer than 5 frames use plain pooling.
   `--no-outlier-rejection` restores plain pooling.

   Measured on synthetic rolls (12 ordinary frames plus outliers):

   | Case | Plain pooling | With rejection |
   |---|---|---|
   | Ordinary roll, no outlier | — | bit-identical to plain |
   | + night shot | 0.48% of range | 0.01% |
   | + overexposed snow scene | 12.3% | 0.01% |
   | + 2 / 4 / 6 snow frames | 13.5 / 14.1 / 14.3% | 0.01 / 0.02 / 0.04% |
   | + 8 snow frames (40% of the roll) | 14.4% | 14.4%: snow counts as normal for this roll |
   | Shadows stopping 0.04 density short of fog, + night | 3.8% | 3.8%: under one D step, kept by design |
   | Shadows stopping 0.08 short of fog, + night | 8.9% | 0.00% |

   End to end (`snow_outlier_does_not_shift_the_roll`): adding one snow
   frame to an 8-frame roll changes frame 1 by mean ΔE2000 11.4 with plain
   pooling, and by 0.0004 with rejection.

   Needs an owner decision: adopt this into FR-LVL-01 (and decide whether
   it should be a per-roll setting in `roll.json`), tune the constants on
   real rolls, or replace it.
2. **"≈ ⅙ stop" per D step (§5.2).** 0.05 negative density is ⅙ stop of
   print *exposure*. The visible change is that times the print-curve slope:
   with the §8 defaults and Hi − Lo ≈ 1.1, about 0.12 print density, or 0.4
   stop at mid-grey. The §12 test checks the exposure relationship.
   Resolved in M2 (#66): a step is now print density at mid-grey (§5.2), so
   a D step is ⅙ stop on the print, on every roll.
3. **rawler is LGPL-2.1.** `halid-raw` stays MIT OR Apache-2.0, but
   distributed binaries link rawler statically. Resolved in SPEC v0.4: the
   §14.1 licence row now lists rawler.

## Gaps filled

| Where | Decision |
|---|---|
| Stage 1 clip flag | Clipped at ≥ 98% of the white level. |
| Stage 1 orientation | RAW orientation tag ignored; the operator rotates (FR-GEO-03). |
| Stage 2 low-pass | Flat reduced to 128 cells on the long edge by per-cell median, then Gaussian σ = 1.5 cells with odd reflection at the edges. |
| FR-LENS-03 thresholds | Warn if > 0.1% of the flat is clipped, or its brightest channel peaks below 25%. |
| Stage 3 `quad` | Full-resolution source pixels (TL, TR, BR, BL); crop = largest axis-aligned box inside the quad after fine rotation. |
| Stage 3 `rotate90`, `fineRotate`, `flip` | Quarter turns clockwise; degrees, clockwise positive; flip before rotate. |
| FR-CONV-02 without frame detection | Auto base = median of the brightest 0.5% unclipped pixels (outside the crop when a quad exists). With auto levels, a base error cancels exactly. |
| Stage 5 ε | 1e-6 (D ≤ 6). |
| B&W collapse | In transmittance, with camera-RGB luminance weights from the camera matrix. |
| FR-LVL-05 without flat | Stats use an ellipse of radius 0.9 (normalised). |
| Degenerate levels | Hi − Lo ≥ 0.05. |
| Levels data model | B&W stores one value in all three slots; unlocked per-frame auto levels for a single frame have no representation (only roll-wide `mode` and locked `levels`). |
| Stage 8 outside [0, 1] | N is not clamped; the rescaled logistic rolls off; stage 10 clips. |
| Stage 9 camera matrix | XYZ→camera rows normalised so camera (1,1,1) → working white, because auto levels already neutralise per channel. |
| Stage 9 temp/tint/saturation | Provisional: ±100 temp/tint = ∓0.25 EV on R/B or G, luminance-preserving; saturation factor 1 + s/100. |
| B&W output | Written as RGB with R = G = B; grey TIFF/ICC left for M3. |
| ICC version | v2.4 profiles, header date pinned so exports are reproducible. |
| Frame ids | `f` + 1-based file-order index, zero-padded to 3 digits. |
| File order | By name only (capture-time fallback arrives with import, M1). |
| §12 stability threshold | 3% of the level range. |
| Outlier rejection constants | k = 3 MADs, minimum gap 0.05 density, at least 5 frames; see conflict 1. |
| CLI export scope | Every non-skipped frame (frames can't be accepted headlessly); `<stem>.tif`. |

## Pending (not done in M0)

- **Print curve: tuned provisionally.** The defaults are now γ = 4.5,
  N₀ = 0.1, Dp_range = 3.0 (§8 started at 4 / 0.5 / 2.1), chosen by the owner
  after a comparison with film-negative-converter. This rests on one roll:
  7 frames of CineStill 400D (C-41, daylight), Panasonic GX9 camera scan,
  no flat, manual crop; not in the repo.
  - **Fit.** Grid search over the logistic family, minimising mean |ΔL*|
    against film-negative-converter's outputs on the 6 well-exposed frames,
    with roll-wide levels.
  - **Result.** Mean |ΔL*| 11.3 → 7.6 and mean ΔE2000 11.9 → 9.5; the L*
    offset is now within about ±5 across the tonal range (it was up to −22).
  - **Colour was not fitted.** Ours is still cooler than theirs. Theirs
    applies camera white balance and the camera matrix to the negative
    before the log, and takes the log of gamma-encoded values, so its tones
    also depend on scan exposure.
  - **The logistic can't express their curve exactly.** The optimum runs to
    a curve with almost no toe (N₀ → 0). Their exact curve dropped into our
    pipeline fits *worse*, because the difference sits upstream, in the
    density computation.
  - **K changes character.** K scales γ, the slope at N₀. With N₀ = 0.1, K
    now mostly opens or compresses the upper tones (K ± 2: mean L* ± 2–4,
    highlights ± 4) and barely moves deep shadows. Consider defining K as
    contrast about a mid-grey pivot (a spec change).
  - **D steps are about 25% coarser in the mid-shadows** (≈ 9 L* per step
    around L* 30–50, versus 7). An underexposed frame needs about 6 steps
    of −D instead of 8+.
  - **Still needed:** more rolls and stocks, and a ColorChecker or grey card
    on film (§12) to tune colour. SPEC.md §8 (v0.4) now lists these
    provisional values.
- **Scan exposure feedback for the §4 guide.** On that roll the film base
  sat at only about 15% of full scale (roughly 2.7 stops under clipping),
  which costs signal in dense highlights. The guide should say to expose
  the *roll* too so the rebate's brightest channel sits just below
  clipping, not only the flat.
- **Real golden fixtures.** The harness, manifest, LFS paths and the ΔE2000
  comparison are ready (`tests/golden/`); no negatives or references are
  committed. The ColorChecker neutrality check needs auto-neutral
  (FR-LVL-07, P1).
- **Exit criterion on a real `flat.NEF`.** Demonstrated on synthetic DNG
  rolls and smoke-tested on real RAWs of ordinary scenes, not on scanned
  negatives.
- **RAW gaps.** Nikon HE/HE★, Sony ARW 32766 and cameras missing from
  rawler's database (see `raw-coverage.md`).
- **Stage 3 beyond crop/rotate.** At M0, perspective (FR-LENS-04), k1
  (FR-LENS-05) and frame detection (FR-GEO-01) were hooks. M2 built all
  three (#36, #37).
- **FR-LENS-03 orientation.** The check compares image dimensions, so it
  can't catch the same camera turned 90° on the stand between the flat and
  the roll. The RAW orientation tag is no help: rawler reports it only for
  DNG, and it's arbitrary with the camera pointing down. M2 (#44) looked
  for a content-based check and didn't find a reliable one:
  - What a flat-field holds is mostly the lens's vignetting, which is
    centred and close to radially symmetric, so it looks the same turned.
    Only the light source's own unevenness turns with the camera, and on
    a good panel that is a few percent: the thing being checked for is
    the smallest part of the signal.
  - The scans have no clean view of the light to compare it with. The
    light through sprocket holes and frame gaps is the only place it
    shows, at a few spots, behind film and dust, and 120 has no sprocket
    holes at all.
  - A check that misfires on good flats would teach people to ignore it.

  So the check stays dimensional (a flat whose size is the scans' turned
  is flagged, "Different orientation from the scans"), and the setup
  library makes the turned-camera case visible instead: each setup shows
  its flat's file and how it is exposed, a new flat is checked against
  the setup's latest scan before it's used, and every scan keeps the flat
  it was made with, so a wrong flat is put right with Change setup… on
  the scans it touched.
- **Crop box.** The M0 crop inside a fine-rotated quad is not the largest
  possible one: it loses about 0.1% of the area at 1° and 12% at 10°.
  Frame detection and perspective (M2) replace it.
- **Memory.** A 12-frame 60 MP roll peaks at a 2.65 GB footprint (limit
  3 GB), and the peak grows slowly with frame count (allocator retention).
  Re-measure with real 60 MP files in M3.
