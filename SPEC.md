# film-converter: Product & Technical Spec

| | |
|---|---|
| **Status** | Draft |
| **Version** | 0.3 |
| **Date** | 2026-09-29 |
| **Owner** | DraxNoid |
| **License** | Dual-licensed: MIT OR Apache-2.0 |

A cross-platform desktop app that turns camera-scanned film negatives into finished positives. You correct a whole roll the way a lab operator does on a Frontier-style scanner, entirely from the keyboard.

**Conventions**

- Requirements have stable IDs: `FR-<AREA>-nn` for functional and `NFR-<AREA>-nn` for non-functional. Reference them from issues and PRs. When a requirement is dropped, retire its ID; never reuse it.
- Priorities:
  - **P0**: must have for v1.
  - **P1**: v1 nice-to-have.
  - **P2**: later.
- In key names, "Ctrl" means Cmd on macOS.

## Contents

1. [Overview](#1-overview)
2. [Goals and non-goals](#2-goals-and-non-goals)
3. [Users and use cases](#3-users-and-use-cases)
4. [User workflow](#4-user-workflow)
5. [Lab mode](#5-lab-mode)
6. [Functional requirements](#6-functional-requirements)
7. [Keyboard shortcuts](#7-keyboard-shortcuts)
8. [Conversion pipeline](#8-conversion-pipeline)
9. [Architecture](#9-architecture)
10. [UI outline](#10-ui-outline)
11. [Non-functional requirements](#11-non-functional-requirements)
12. [Testing and validation](#12-testing-and-validation)
13. [Milestones](#13-milestones)
14. [Open questions](#14-open-questions)
15. [Glossary](#15-glossary)

---

## 1. Overview

**Problem.** Many film shooters now "scan" negatives by photographing them with a digital camera and a macro lens over a light source. It is fast and the quality is high, but the resulting RAW file is an orange-masked, inverted negative. Turning it into a good positive takes three things:

- Removing the film base (the orange mask).
- A per-channel inversion that accounts for how each dye layer responds differently.
- Correcting what the scanning setup adds: vignetting, uneven light, and geometry.

After that, every frame still needs color and density correction.

**Existing tools:**

- **Negative Lab Pro:** a paid plugin that only works inside Lightroom Classic.
- **darktable's negadoctor:** free and capable, but it is one module in a general-purpose editor, so a whole roll takes a lot of slider work.
- **Grain2Pixel and Photoshop actions:** tied to Photoshop, with results that vary.

None of them works like a lab scanner. On a Fuji Frontier or Noritsu, the operator sees a strip of auto-corrected frames. They tap density and C/M/Y keys in fixed steps, press Enter, and move on. A skilled operator corrects a 36-exposure roll in a few minutes.

**The gap.** There is no standalone, cross-platform, non-subscription app built around whole rolls that feels like running a lab scanner.

**Product principle:** *A full roll, corrected in minutes, hands on the keyboard.*

## 2. Goals and non-goals

### Goals (v1)

- Convert **C-41 color** and **B&W** negatives from **camera RAW** scans.
- A keyboard-driven **Lab mode**: roll-wide auto correction, then fixed-step D/C/M/Y/K corrections on each frame, with accept and advance.
- Correct the scanning setup:
  - Flat-field for vignetting and uneven light.
  - Distortion and perspective.
  - Straighten and crop.
- Non-destructive editing, with project state saved per roll.
- High-quality 16-bit TIFF and 8-bit JPEG export with embedded ICC profiles.
- macOS, Windows and Linux.

### Non-goals (v1)

- E-6 slide film ([#2](https://github.com/DraxNoid/film-converter/issues/2)) and ECN-2 motion-picture film ([#3](https://github.com/DraxNoid/film-converter/issues/3)). Planned for later.
- Flatbed or dedicated-scanner TIFF input ([#1](https://github.com/DraxNoid/film-converter/issues/1)). Planned for later.
- JPEG or phone-photo input.
- Infrared dust and scratch removal. A camera scan has no IR channel.
- Controlling scanners or cameras (tethering).
- A catalog or asset manager, cloud sync, accounts, or collaboration.
- Mobile apps.
- Reproducing the color rendering of Frontier, Noritsu or any other commercial scanner. We copy the **workflow**, not proprietary color science.

## 3. Users and use cases

**Primary users**

- **Home camera-scanners.** Hobbyists and enthusiasts shooting 35mm and 120, who scan with a mirrorless or DSLR camera and a macro lens. They want consistent results quickly, without a Lightroom subscription.
- **Former lab operators and heavy shooters.** People with Frontier or Noritsu muscle memory who want the same fast, repeatable correction loop.

**Key use cases**

1. **Whole roll in Lab mode.** Import 36 frames, let the app auto-correct them, then go through the grid, nudging frames that are off and accepting the rest. Target: under 5 minutes (NFR-PERF-06).
2. **Hero frame.** Open one frame in the detail view to fine-tune levels, crop and straightening before a large print.
3. **Revisit a roll.** Reopen a roll months later with every correction and accept state intact, change the export settings, and export again.

## 4. User workflow

The main flow is **Lab mode**:

```
Import roll ─► Detect frames ─► Choose film type ─► Sample film base ─► Auto-correct roll
     │                                                                        │
     └─ attach scan setup (flat-field frame)                                  ▼
                                               ┌──── Correction grid (Lab mode) ────┐
                                               │  adjust D/C/M/Y/K ─► Enter accept  │
                                               │  ─► next frame ─► next page        │
                                               └──────────────────┬─────────────────┘
                                                                  ▼
                                                             Export roll
```

1. **Import a roll** (`Ctrl+I`, or drop a folder on the window). A roll is one folder of RAW files, one frame per file. Attaching a **scan setup**, which carries the flat-field frame, is recommended but not required (FR-IMP-06). The last-used setup is preselected.
2. **Detect frames.** The app finds the image area inside the film rebate and holder. It sets the crop and applies auto-straighten (P1).
3. **Choose the film type**: C-41 (the default) or B&W.
4. **Sample the film base.** This happens automatically from the unexposed rebate, once for the whole roll. You can override it with the eyedropper.
5. **Auto-correct.** Roll-wide auto levels give every frame a consistent starting point, which is step 0.
6. **Correction grid.** Tap the D/C/M/Y/K keys to adjust the active frame, press `Enter` to accept it and move to the next, and keep going page by page.
7. **Export** the accepted frames (`Ctrl+E`).

Press `Z` at any point to open the **detail view** for one frame. It has sliders, crop, lens corrections, a histogram and the before/after view.

### How to shoot a flat-field frame

A flat-field frame records the combined falloff of your lens and light source, so the app can divide it out. It is optional but strongly recommended. Shoot it once per scanning setup and reuse it on every roll.

- Use the **same lens, aperture, focus distance and magnification** as the roll. Don't refocus or zoom between the flat and the roll.
- Leave the holder empty (just the light source), or put **clear, unexposed leader** in it. Clear leader also normalizes the film base.
- Expose so the brightest channel sits **just below clipping**. The app checks this (FR-LENS-03).
- Shoot RAW with the same camera and settings. A slightly defocused flat is fine, even useful, because the app blurs it anyway.
- Take a new flat whenever you change the lens, aperture, magnification or light source.

## 5. Lab mode

Lab mode is the core of the product. It is modeled on how operators work lab scanners such as the Fuji Frontier. In the app it is called **Lab mode**; "Frontier" is a Fujifilm trademark and does not appear in the UI.

### 5.1 The correction grid

- The grid shows one **page** of frames: 1, 2, 4, **6 (the default)**, 8 or 12 per page. `V` cycles through the sizes.
- The **active frame** is outlined. Every correction key acts on it.
- Each tile shows:
  - The **frame number**.
  - The **step readout**, for example `D+2 C0 M-1 Y+1 K0`.
  - The **state**: *Auto*, *Corrected*, *Accepted* or *Skipped*.
- The status bar shows roll progress ("14/36 accepted"), the film type, the levels mode and a strip of key hints.

### 5.2 Step corrections

The operator corrects in **integer steps** on top of the auto result. Step 0 always means "as auto-corrected", so the readout shows exactly what the operator changed.

| Control | Meaning | Default step | Range |
|---|---|---|---|
| **D** | Density (overall brightness, the way a print responds to exposure) | 0.05 density (≈ ⅙ stop) | ±40 |
| **C** | Cyan ↔ red | 0.025 density (≈ 2.5 CC) | ±40 |
| **M** | Magenta ↔ green | 0.025 density | ±40 |
| **Y** | Yellow ↔ blue | 0.025 density | ±40 |
| **K** | Contrast (slope of the print curve) | ×1.05 slope | ±10 |

- Holding **Shift** applies ×4 steps.
- Step sizes are user-configurable.
- **Sign convention (lab / print density, decided in §14.1):** `+D` makes the frame **darker** and `−D` makes it **lighter**. `+C` makes it **more cyan**. `+M` and `+Y` work the same way for magenta and yellow. Lab conventions differ, so a setting flips the convention for density and color independently.
- The steps are density offsets applied inside the pipeline (§8, step 6). They behave the same on every frame, whatever it contains.

### 5.3 Accept, advance, carry over

- `Enter` or `Space` **accepts** the active frame and moves to the next frame that isn't skipped. After the last frame on a page, it moves to the next page.
- Changing an accepted frame puts it back to *Corrected* until it is accepted again. Accepted always means "an operator signed off on exactly this".
- **Carry-over** handles runs of the same scene or light:
  - `=` applies the **previous** frame's steps to the active frame.
  - `Ctrl+Shift+Enter` applies the active frame's steps to **every remaining frame that isn't accepted**.
- `Backspace` resets the active frame's steps to auto.
- `X` marks a frame as **skipped**, for fogged leader, blanks or duplicates. Skipped frames are left out of export and out of roll-wide statistics.
- When you export, the app lists any frames that aren't accepted and offers: *Export accepted only*, *Export all*, or *Cancel*.

### 5.4 Lab-mode requirements

| ID | Requirement | Priority |
|---|---|---|
| FR-LAB-01 | The correction grid shows a page of N frames (1/2/4/6/8/12, default 6) with the active frame outlined and roll progress in the status bar. | P0 |
| FR-LAB-02 | Each tile shows the frame number (file order), the step readout and the state (Auto / Corrected / Accepted / Skipped). | P0 |
| FR-LAB-03 | D, C, M, Y and K step corrections apply to the active frame as integer offsets from the auto result. Each step is undoable. | P0 |
| FR-LAB-04 | Default step sizes are as listed in §5.2. Shift gives ×4 steps, and step sizes are configurable in settings. | P0 |
| FR-LAB-05 | Lab sign convention by default (`+D` darker, `+C` more cyan). Separate toggles invert the density and color conventions. | P0 |
| FR-LAB-06 | Accept and advance (`Enter`/`Space`) moves past skipped frames and wraps onto the next page. | P0 |
| FR-LAB-07 | Editing an accepted frame puts it back to *Corrected*. | P0 |
| FR-LAB-08 | Skipping a frame (`X`) excludes it from export and from roll-wide statistics. | P0 |
| FR-LAB-09 | Carry-over: apply the previous frame's steps (`=`), or apply the active frame's steps to all remaining frames that aren't accepted (`Ctrl+Shift+Enter`). | P0 |
| FR-LAB-10 | `Backspace` resets the active frame's steps to auto. | P0 |
| FR-LAB-11 | Each frame has its own undo/redo history of every change. | P0 |
| FR-LAB-12 | An export guard lists frames that aren't accepted and offers to export accepted only, export all, or cancel. | P0 |
| FR-LAB-13 | On B&W rolls only D and K are active. The C/M/Y keys do nothing, and their readouts are greyed out. | P0 |
| FR-LAB-14 | Accept page (`Shift+Enter`) accepts every frame on the current page and moves to the next page. | P1 |
| FR-LAB-15 | A reference frame can be pinned and shown next to the grid, for matching. | P1 |
| FR-LAB-16 | The frame number is read from the film's edge print (DX/frame numbers). | P2 |
| FR-LAB-17 | Hardware controllers (MIDI, Stream Deck and similar) map to the same action IDs as the keyboard. | P2 |

## 6. Functional requirements

### 6.1 Import

| ID | Requirement | Priority |
|---|---|---|
| FR-IMP-01 | Open a roll: one folder of RAW files, one frame per file, sorted by filename, with capture time as the fallback. Opened with `Ctrl+I`, a folder picker, or drag and drop. | P0 |
| FR-IMP-02 | Supported formats: CR2, CR3, NEF, ARW, RAF (Bayer and X-Trans), ORF, RW2, PEF, DNG. | P0 |
| FR-IMP-03 | Thumbnails from the embedded previews appear at once. Each is replaced by its converted proxy as that proxy becomes ready. | P0 |
| FR-IMP-04 | Proxy generation and roll analysis run in the background with progress shown. Frames can be used as soon as they are ready. | P0 |
| FR-IMP-05 | The film type (C-41 by default, or B&W) is chosen at import and can be changed per roll. | P0 |
| FR-IMP-06 | A scan setup (flat-field) can be attached at import, with the last-used setup preselected. It is **recommended, not required**. Without one, import still goes ahead: a non-blocking notice links to the flat-field guide, the roll shows a *No flat-field* badge, and the levels statistics mask the edge falloff (FR-LVL-05). | P0 |
| FR-IMP-07 | Roll metadata: film stock, film camera, lens, shooting dates and notes. | P1 |
| FR-IMP-08 | Several frames in one RAW, such as a whole 35mm strip or a 120 multi-frame shot, can be split into frames. | P2 |

### 6.2 Frame geometry

| ID | Requirement | Priority |
|---|---|---|
| FR-GEO-01 | Auto frame detection finds the image area inside the rebate and holder and produces a crop quadrilateral. | P0 |
| FR-GEO-02 | Manual crop with aspect presets (3:2, 6×4.5, 6×6, 6×7, 6×9, 65:24, free). | P0 |
| FR-GEO-03 | Rotate by 90° (`[` / `]`) and flip horizontally (`H`) for film loaded emulsion-side up. | P0 |
| FR-GEO-04 | Manual fine rotation of ±10° in 0.1° steps. | P0 |
| FR-GEO-05 | The rebate, sprocket holes and holder are masked out of all image statistics (levels, base, neutral). | P0 |
| FR-GEO-06 | Auto-straighten from the angle of the detected frame edges. | P1 |
| FR-GEO-07 | Crop edges can be nudged with the keyboard in crop mode. | P1 |
| FR-GEO-08 | Crop and rotation can be applied to selected frames or the whole roll. | P1 |

### 6.3 Lens and light corrections

**Why this matters more for negatives:** corner falloff from vignetting or an uneven light source reads to the converter as *thinner film*. Inversion then turns it into **bright corners**. Because each channel is inverted separately, the corners also **shift color**. This has to be fixed *before* inversion (§8, step 2).

| ID | Requirement | Priority |
|---|---|---|
| FR-LENS-01 | **Flat-field correction.** The flat frame is decoded, low-pass blurred so dust and texture on the light source don't imprint, normalized per channel, and divided out in linear space. This one step removes both lens vignetting and uneven light. | P0 |
| FR-LENS-02 | **Scan setups** can be reused across rolls: name, flat-field frame, lens and magnification. They are managed in a small library. | P0 |
| FR-LENS-03 | **Flat-field validation.** The app warns when the flat is clipped, underexposed (brightest channel below about 25% of full scale), or doesn't match the roll's camera, size or orientation. | P0 |
| FR-LENS-04 | **Perspective / keystone correction** from the four detected frame corners, with manual corner handles as the override. | P1 |
| FR-LENS-05 | **Radial distortion** as a manual k1 slider. A dedicated macro lens needs almost none; zooms and extension-tube setups do. | P1 |
| FR-LENS-06 | **Automatic distortion estimation:** fit k1 so the detected frame edges come out straight. | P2 |
| FR-LENS-07 | **Profile-based vignetting** from the lensfun database, as a fallback when there is no flat. It is less accurate at macro distances, because the profiles are calibrated at normal focus distances. The app reads the lensfun database directly and implements the correction models in Rust, rather than linking the C library (§9.7). | P2 |
| FR-LENS-08 | **Lateral chromatic aberration** as a radial scale per channel. After inversion, CA fringes appear in the complementary colors. | P2 |

### 6.4 Film base and conversion

| ID | Requirement | Priority |
|---|---|---|
| FR-CONV-01 | C-41 and B&W conversion modes (§8). | P0 |
| FR-CONV-02 | The film base is sampled automatically from the unexposed rebate of each frame. The roll base is the per-channel median of those samples. | P0 |
| FR-CONV-03 | A manual base eyedropper samples a region, not a single pixel, and can be used on any frame, including its rebate. | P0 |
| FR-CONV-04 | A frame can override the roll base, for example for a frame from a different roll. | P1 |
| FR-CONV-05 | B&W source channel: luminance (the default), R, G or B. | P1 |

### 6.5 Auto levels

Auto levels set each channel's black and white points in density, which also cancels the different contrast of each dye layer. The default is **roll-wide**. Per-frame auto levels would stretch a night shot or a snow scene toward middle grey and make frames of the same scene drift apart.

| ID | Requirement | Priority |
|---|---|---|
| FR-LVL-01 | **Roll-wide levels are the default.** Black and white points per channel come from a pooled, subsampled histogram of every frame that isn't skipped. | P0 |
| FR-LVL-02 | **Per-frame auto levels** can be chosen per roll or per frame. | P0 |
| FR-LVL-03 | **Per-frame lock:** a frame can switch to its own levels and lock them, so later roll-wide recalculations don't change it. | P0 |
| FR-LVL-04 | Adjustable clip percentages, defaulting to 0.1% at the low end and 0.1% at the high end. | P0 |
| FR-LVL-05 | Statistics sample only the pixels inside the crop. They mask out the rebate, sprocket holes, clipped pixels, and any edge falloff left when there is no flat-field. | P0 |
| FR-LVL-06 | Levels are computed from **uncorrected** density, so the operator's steps are never cancelled out. They are recalculated when skip or crop changes; the steps are kept. | P0 |
| FR-LVL-07 | **Auto neutral:** grey-world or brightest-neutral estimation, with the neutral picker as the override. | P1 |

### 6.6 Detail adjustments

These live in the detail view (`Z`). Every control can be reached by keyboard (FR-KEY-07).

| ID | Requirement | Priority |
|---|---|---|
| FR-ADJ-01 | Exposure in EV, applied to the positive after the print curve. It is separate from the D steps, which shift density before the curve, the way a print responds. | P0 |
| FR-ADJ-02 | Temperature and tint in the working space, plus a neutral picker that samples a region. | P0 |
| FR-ADJ-03 | Per-channel black and white point overrides, on top of auto levels. | P0 |
| FR-ADJ-04 | Contrast and tone-curve presets, and saturation. | P0 |
| FR-ADJ-05 | "Look" profiles (Neutral, Soft, Punchy), each a set of print-curve parameters (§8, step 8). | P1 |
| FR-ADJ-06 | User presets: save and apply named sets of settings. | P1 |
| FR-ADJ-07 | An editable point tone curve. | P2 |

### 6.7 Roll tools

| ID | Requirement | Priority |
|---|---|---|
| FR-ROLL-01 | Copy and paste settings between frames (`Ctrl+C` / `Ctrl+V`). | P0 |
| FR-ROLL-02 | Paste only chosen groups: Lab steps, levels, geometry, adjustments. | P1 |
| FR-ROLL-03 | Select several frames in the grid (`Shift+Arrow`) and sync settings to the selection. | P1 |

### 6.8 Viewing

| ID | Requirement | Priority |
|---|---|---|
| FR-VIEW-01 | Hold `\` for a before/after view: the auto result at step 0, or the uncorrected inversion. | P0 |
| FR-VIEW-02 | An RGB histogram in the detail view. | P0 |
| FR-VIEW-03 | Zoom to fit and to 100%, plus zoom in and out. | P0 |
| FR-VIEW-04 | Clipping warnings overlaid on the image (`J`). | P1 |
| FR-VIEW-05 | **GPU-accelerated previews:** a *Preview rendering* setting of Auto (the default), GPU or CPU. Auto uses the GPU when a startup self-test passes and otherwise falls back to CPU. Export always uses the CPU path (§9.4). | P1 |

### 6.9 Export

| ID | Requirement | Priority |
|---|---|---|
| FR-EXP-01 | 16-bit TIFF (uncompressed or Deflate) and 8-bit JPEG with a quality setting. | P0 |
| FR-EXP-02 | Color spaces sRGB, Adobe RGB (1998)-compatible, and ProPhoto RGB, with the ICC profile embedded. | P0 |
| FR-EXP-03 | Scope: accepted frames (the default), all frames that aren't skipped, or the current selection. | P0 |
| FR-EXP-04 | Filename templates with the tokens `{roll}`, `{frame}`, `{n:02}`, `{stock}`, `{date}` and `{original}`. Existing files are never overwritten silently. | P0 |
| FR-EXP-05 | A background export queue with progress and cancel. The app stays usable while exporting. | P0 |
| FR-EXP-06 | Output size: full resolution or long-edge resize. | P1 |
| FR-EXP-07 | Metadata:<br>• **EXIF describes the scanning camera.** Make, Model, lens and the scan exposure are carried over from the source RAW. `DateTimeOriginal` is therefore the **scan** time.<br>• **Roll metadata (FR-IMP-07) goes in XMP:** film stock, film camera, film lens, shooting date and notes, in an app namespace (`fc:`). The film stock is also added to the keywords (`dc:subject`) so other apps can read it.<br>• The film camera is **never** written into the EXIF Make/Model fields. | P1 |
| FR-EXP-08 | Export presets. | P1 |
| FR-EXP-09 | Linear DNG positive output. | P2 |

### 6.10 Persistence

| ID | Requirement | Priority |
|---|---|---|
| FR-DATA-01 | Editing is non-destructive. RAW files are never modified. | P0 |
| FR-DATA-02 | Roll state is saved in `<roll>/.filmconv/roll.json` with a `schemaVersion` field. If the folder is read-only, the app falls back to its data directory, keyed by the roll's path. | P0 |
| FR-DATA-03 | Autosave: debounced to about 500 ms, and written atomically (write a temp file, then rename). | P0 |
| FR-DATA-04 | Reopening a roll restores all state: steps, accept and skip states, levels, geometry, adjustments, and the grid position. | P0 |
| FR-DATA-05 | Older schema versions are migrated forward automatically. | P0 |
| FR-DATA-06 | Scan setups, presets, key maps and preferences are stored in the app's config directory. | P0 |

## 7. Keyboard shortcuts

The app is keyboard-first (NFR-KEY-01). Each shortcut triggers an **action ID**, for example `lab.d.plus` or `nav.accept`. Key maps are data, so presets, remapping and hardware controllers (FR-LAB-17) all share the same actions.

### 7.1 Keyboard requirements

| ID | Requirement | Priority |
|---|---|---|
| FR-KEY-01 | Keys match on **physical position** (`KeyboardEvent.code`), not the typed character, so the correction block sits in the same place on QWERTY, AZERTY and QWERTZ keyboards. | P0 |
| FR-KEY-02 | Two built-in presets: **Letters** (the default) and **Numpad**. | P0 |
| FR-KEY-03 | `?` opens a shortcut overlay for the active preset and context. | P0 |
| FR-KEY-04 | Holding a correction key repeats at the operating system's key-repeat rate. Actions apply immediately, but renders are coalesced so the preview always shows the latest state and never builds a backlog. | P0 |
| FR-KEY-05 | Focus model: `Esc` sends focus back to the image, so correction keys work. Text fields capture keys while they are focused. | P0 |
| FR-KEY-06 | Remapping: any action can be rebound, conflicts are detected per context, and key maps can be imported and exported. | P1 |
| FR-KEY-07 | Every detail-view control can be reached with `Tab` / `Shift+Tab`. `↑` / `↓` adjust the focused control, and holding `Shift` gives coarse steps. | P0 |
| FR-KEY-08 | Key hints use the viewer's real layout labels where the Keyboard Map API exists (WebView2 on Windows). Elsewhere a layout picker in settings chooses the labels. | P1 |

### 7.2 Correction block (Letters preset, the default)

The left hand rests on the block: `+` on the top row, `−` on the home row. The right hand navigates.

| | D | C | M | Y | K (contrast) |
|---|---|---|---|---|---|
| **+** | `Q` | `W` | `E` | `R` | `T` |
| **−** | `A` | `S` | `D` | `F` | `G` |

Hold `Shift` with any of these for ×4 steps.

### 7.3 Numpad preset

This lets one hand do everything, like a dedicated correction keypad.

| | D | C | M | Y | K |
|---|---|---|---|---|---|
| **+** | `Num +` | `Num 7` | `Num 8` | `Num 9` | `Num 3` |
| **−** | `Num −` | `Num 4` | `Num 5` | `Num 6` | `Num 1` |

`Num 0` resets the frame, `Num Enter` accepts, and `Num .` skips. All other keys stay as in the Letters preset.

### 7.4 Full default map

| Action | Keys | Context |
|---|---|---|
| D / C / M / Y / K ± | See §7.2 (`Shift` = ×4) | Grid, Detail |
| Reset frame steps to auto | `Backspace` | Grid, Detail |
| Reset all frame adjustments (not geometry) | `Ctrl+Backspace` | Grid, Detail |
| Accept and next | `Enter` or `Space` | Grid, Detail |
| Accept page and next page | `Shift+Enter` | Grid |
| Skip / unskip frame | `X` | Grid, Detail |
| Apply previous frame's steps | `=` | Grid, Detail |
| Apply steps to remaining frames that aren't accepted | `Ctrl+Shift+Enter` | Grid |
| Previous / next frame | `←` / `→` | Grid, Detail |
| Up / down one grid row | `↑` / `↓` | Grid |
| Extend selection | `Shift+←→↑↓` | Grid |
| Previous / next page | `PageUp` / `PageDown` | Grid |
| First / last frame | `Home` / `End` | Grid, Detail |
| Toggle grid ↔ detail view | `Z` | Grid, Detail |
| Cycle grid size | `V` | Grid |
| Before/after (hold) | `\` | Grid, Detail |
| Rotate 90° left / right | `[` / `]` | Grid, Detail |
| Flip horizontal | `H` | Grid, Detail |
| Crop mode (`Enter` to commit, `Esc` to cancel) | `C` | Detail |
| Clipping warnings | `J` | Detail |
| Zoom in / out | `Ctrl+=` / `Ctrl+−` | Detail |
| Zoom to fit / 100% | `Ctrl+0` / `Ctrl+1` | Detail |
| Next / previous control | `Tab` / `Shift+Tab` | Detail |
| Return focus to image, close overlay, cancel mode | `Esc` | All |
| Undo / redo | `Ctrl+Z` / `Ctrl+Shift+Z` | All |
| Copy / paste settings | `Ctrl+C` / `Ctrl+V` | Grid, Detail |
| Import roll | `Ctrl+I` | All |
| Export roll | `Ctrl+E` | All |
| Shortcut overlay | `?` | All |

In crop mode, `Enter` commits the crop instead of accepting the frame. No other key has two meanings within the same context.

## 8. Conversion pipeline

All processing is in **32-bit float**. Stages 1–5 depend only on the source file, the scan setup, the geometry and the film base, so they are **cached**. Stages 6–10 re-run on every keypress or slider change. Stages 6–8 are per-channel 1-D functions of density, so they are baked into a per-channel lookup table. For previews, stages 9–10 run on the CPU, or on the GPU when GPU previews are on (FR-VIEW-05, §9.4). Export always runs on the CPU.

```mermaid
flowchart LR
  subgraph cached["Cached per frame - recomputed when flat, geometry or base changes"]
    S1["1 Decode + demosaic"] --> S2["2 Flat-field"] --> S3["3 Geometry"] --> S4["4 Base normalize"] --> S5["5 Density"]
  end
  subgraph live["Live - every keypress or slider - CPU, or GPU for previews"]
    S6["6 Lab steps"] --> S7["7 Levels"] --> S8["8 Print curve"] --> S9["9 Working-space color"] --> S10["10 Output transform"]
  end
  S5 --> S6
```

### Stages

```
 1  I_c   = demosaic(raw − black) / (white − black)      linear camera-native RGB, unity WB multipliers
 2  I'_c  = I_c / F̂_c                                     F̂_c = blur(flat_c) / mean(blur(flat_c))
 3  I''   = warp(I', geometry)                            distortion → perspective → rotation → crop, one resample
 4  T_c   = I''_c / B_c                                   B = film base RGB (sampled in uncropped coordinates)
 5  D_c   = −log10(max(T_c, ε))                           negative density above base
 6  D'_c  = D_c − Δ_c,   Δ_c = s_D·d + s_col·k_c           k_R = c, k_G = m, k_B = y   (Lab steps)
 7  N_c   = (D'_c − Lo_c) / (Hi_c − Lo_c)                  Lo/Hi from UNCORRECTED D_c (roll or frame)
 8  P_c   = print(N_c; γ·1.05^k, N₀, Dp_range)             linear positive
 9  RGB   = M_cam→2020 · P  → neutral/WB → exposure → saturation      linear Rec.2020 working space
10  out   = OETF(M_2020→export · RGB)                     encode to sRGB / Adobe RGB-compatible / ProPhoto, 8 or 16 bit
```

**Notes by stage**

1. **Decode.** Subtract the black level, scale to the white level, and demosaic. X-Trans (Fuji RAF) needs its own demosaic. Proxies use a fast 2×2 (Bayer) or 3×3 (X-Trans) "superpixel" reduction. Export uses a high-quality demosaic.
   - **No camera tone curve and no as-shot white balance.** Stage 4 divides each channel by the film base, which cancels any per-channel gain. The camera's white balance therefore makes no difference, and multiplying by 1 on every channel keeps the math simple.
   - Pixels that clip in the RAW (seen through sprocket holes, for example) are flagged in a mask.
2. **Flat-field.** This must come before inversion (see §6.3). If the flat was shot through clear leader, `B ≈ 1` after this stage, and the flat has normalized the film base as well.
3. **Geometry.** Do the resampling once, on linear data. The film base and the rebate mask are sampled in **uncropped** coordinates, because the rebate lies outside the crop.
4. **Base normalization.** Dividing by the base removes the orange mask. `T` is transmittance relative to clear film base.
5. **Density.** `D` is ≈ 0 at the film base (scene shadows) and rises toward the highlights.
6. **Lab steps.** Negative density maps to positive brightness, so **lowering** density darkens the positive:
   - `+d` lowers every channel, so the positive gets darker.
   - `+c` lowers red density. The positive has less red, which means **more cyan**, just like adding cyan to a print.
   - Cyan dye absorbs red, magenta absorbs green and yellow absorbs blue. That is why each color step works on the complementary channel.
   - The default step sizes are `s_D = 0.05` and `s_col = 0.025` (FR-LAB-04).
   - The sign-inversion settings (FR-LAB-05) flip the sign of `d` and/or of `c, m, y`.
7. **Levels.** `Lo`/`Hi` are the per-channel clip percentiles of the **uncorrected** `D`, masked as in FR-LVL-05. The steps are applied before normalization but excluded from the statistics, so auto levels never undo the operator.
8. **Print curve.** A paper-like characteristic curve. `N` is proportional to the negative's log exposure:

   ```
   S(N)  = logistic(γ_k · (N − N₀)), rescaled so S(0) = 0 and S(1) = 1
   D_p   = Dp_range · (1 − S(N))           print density
   P     = 10^(−D_p)                       linear positive (reflectance)
   ```

   - The defaults are `γ = 4`, `N₀ = 0.5` and `Dp_range = 2.1`, which gives about 7 stops of print range. They are tuned during M0.
   - **K** steps scale γ by 1.05ᵏ.
   - The look profiles (FR-ADJ-05) are presets of `γ`, `N₀` and `Dp_range`.
9. **Working-space color.** The camera matrix comes from the RAW metadata or the decoder's database. After it come the neutral picker and auto-neutral as white-balance gains, then exposure (FR-ADJ-01), then saturation.
   - Film dyes aren't colorimetric, so this matrix is an approximation. The operator's C/M/Y steps handle what's left.
10. **Output transform.** Convert with a matrix into the export space, apply its transfer function, and dither when writing 8-bit files. ICC transforms and profile embedding use Little CMS.

**B&W path.** Stages 1–5 run on RGB, then collapse to one channel: luminance by default, or R, G or B (FR-CONV-05). Stages 6–8 apply only `d` and `k`, stage 9 is skipped except for exposure, and the output is written as grayscale or RGB.

**Why density.** Every Lab-mode correction is an additive offset in density. That makes the corrections cheap to apply (a lookup table), predictable (one step always means the same amount), independent of the image content, and physically the same as a print exposure correction.

## 9. Architecture

### 9.1 Stack

- **Shell:** Tauri 2, using the system webview: WKWebView on macOS, WebView2 on Windows, WebKitGTK on Linux.
- **Core:** Rust in a Cargo workspace. Processing is parallelized with `rayon`.
- **Frontend:** React with TypeScript and Vite.
  - Each grid tile is a memoized component keyed by frame ID and render revision.
  - Each tile subscribes only to its own frame's state, not to one object for the whole roll.
  - Together these mean a keypress re-renders only one tile (NFR-PERF-01).

### 9.2 Workspace layout

```
film-converter/
├── crates/
│   ├── fc-core/     # pipeline stages, data model (Roll/Frame/…), stats, LUT baking — no I/O, no UI
│   ├── fc-raw/      # RAW decode + demosaic (rawler primary; LibRaw via FFI as fallback)
│   ├── fc-io/       # TIFF/JPEG writers, ICC (lcms2), EXIF/XMP, roll.json persistence + migrations
│   └── fc-cli/      # headless batch conversion; also the golden-image regression harness
├── app/             # Tauri shell: commands, events, preview protocol, job queue
└── ui/              # React + TypeScript + Vite frontend: grid, detail view, action dispatcher, key maps
```

### 9.3 State and IPC

- **The Rust side holds the source of truth.** It keeps the in-memory `RollState`, and the UI renders from snapshots and events.
- **Commands:**
  - `open_roll(path, setup_id)`
  - `get_roll_state()`
  - `apply_action(frame_id, action_id)`
  - `set_settings(frame_ids, patch)`
  - `export(options)`
  - `cancel_job(job_id)`
- **Events:**
  - `import_progress`
  - `frame_updated { frame_id, rev }`
  - `roll_stats_updated`
  - `export_progress`
- **Keyboard:** `keydown` → the active key map (by `code` and context) → an action ID → the UI dispatcher → `apply_action`. The UI never computes corrections itself.

### 9.4 Previews

- **Proxies:**
  - Grid tiles use a proxy about **1024 px** on the long edge.
  - The detail view uses one about **2560 px** on the long edge.
  - Both are generated at import and cached on disk in the OS cache directory, not in the roll folder.
- **Density cache:** the stage 5 density buffer is kept in memory for the current page and the next one, with LRU eviction. Other frames rebuild it from their cached proxy when needed.
- **A keypress** re-bakes the active frame's per-channel lookup tables (stages 6–8) and runs stages 9–10 on its tile only. Target: under 50 ms (NFR-PERF-01).
- **Coalescing:** each frame has a render revision number. The render worker drops stale jobs, so holding a key never builds a backlog.
- **Transport:** a Tauri custom URI scheme, `fc://preview/{frame}?size=tile|detail&rev=n`, which Windows serves as `http://fc.localhost/…`. Tiles are sent as quality-90 sRGB JPEGs. The `rev` parameter busts the webview cache.
- **Prefetch:** when you accept frames or turn pages, the next page's tiles and density caches are warmed up in the background.

#### GPU preview mode (FR-VIEW-05)

- **Where it runs:** in the webview, with **WebGL2**.
  - Rust never touches pixels per keypress. Rust sends the frame's stage 5 density buffer **once**, as a binary response from the preview protocol, uploaded as a 32-bit float texture. It is sent again only when the flat, geometry or base changes. Half-float would show visible banding after the print curve.
  - **Per keypress:** `apply_action` returns the updated correction, the per-channel lookup table for stages 6–8, and the stage 9 parameters. Rust bakes the lookup table with the same code the CPU path uses, so it stays the source of truth.
  - The shader only does the lookup (interpolated), the 3×3 matrix, the white-balance gains, exposure, saturation and sRGB encoding. That keeps the second, GPU implementation down to stages 9–10, which is a small surface to keep in sync.
- **Why not wgpu in Rust:** GPU work in Rust would still need a readback, JPEG encoding and IPC transfer on every keypress. That is most of the latency this mode exists to remove.
- **Why not WebGPU:** it isn't yet reliably available in all three system webviews.
- **Setting:** *Preview rendering* can be Auto (the default), GPU or CPU.
  - Auto uses the GPU when WebGL2 is available **and** a startup self-test passes. The self-test renders a known density patch and compares it with the CPU result.
  - Otherwise Auto falls back to CPU. That can happen on WebKitGTK with some drivers.
  - A failed GPU context (context loss) falls back to CPU silently, and the status bar notes it.
- **Always computed in Rust on a subsample**, whatever the mode: the histogram and the clipping statistics.
- **Memory:** density textures are kept for the current page and the next one, following the density cache's LRU. A 1024 px tile is about 8 MB.

### 9.5 Export

- A job queue with a bounded worker pool. The pool is sized by core count and by memory: one 60 MP frame in f32 RGB is about 720 MB.
- Each job decodes at full resolution with the high-quality demosaic and runs stages 1–10. It writes to a temporary file and then renames it.
- Every job reports progress and can be cancelled.

### 9.6 Data model

- **In memory, in Rust:** `Roll`, `Frame`, `ConversionSettings`, `LabCorrection` and `ScanSetup`.
- **Undo:** each frame's undo history is kept in memory for the session and is not saved.
- **On disk:** the roll file looks like this.

```json
{
  "schemaVersion": 1,
  "roll": {
    "name": "2026-09 Portra 400",
    "filmType": "c41",
    "stock": "Kodak Portra 400",
    "scanSetupId": "macro100-1to1-panel"
  },
  "base": { "mode": "auto", "rgb": [0.842, 0.463, 0.271] },
  "levels": {
    "mode": "roll",
    "clipLow": 0.001,
    "clipHigh": 0.001,
    "roll": { "lo": [0.02, 0.03, 0.05], "hi": [1.21, 1.38, 1.52] }
  },
  "grid": { "pageSize": 6, "activeFrame": 14 },
  "frames": [
    {
      "id": "f012",
      "file": "DSC_0012.NEF",
      "index": 12,
      "state": "accepted",
      "lab": { "d": 2, "c": 0, "m": -1, "y": 1, "k": 0 },
      "levels": null,
      "geometry": {
        "rotate90": 0,
        "flip": false,
        "fineRotate": -0.4,
        "k1": 0.0,
        "quad": [[112, 96], [5890, 101], [5886, 3930], [108, 3925]]
      },
      "adjust": { "exposure": 0.0, "temp": 0, "tint": 0, "saturation": 0, "look": "neutral" }
    }
  ]
}
```

- `levels: null` means the frame follows the roll levels. A frame with locked per-frame levels (FR-LVL-03) stores its own `lo` and `hi`.
- Scan setups live in the app's config directory. Rolls reference them by ID.

### 9.7 Key libraries (candidates)

| Need | Candidate | Note |
|---|---|---|
| RAW decode | `rawler` | Pure Rust. Its coverage has to be checked against FR-IMP-02 (§14.2). |
| RAW fallback | LibRaw (FFI) | Broadest camera coverage; LGPL/CDDL. |
| Lens profiles (P2) | The lensfun database, read in Rust | The app parses lensfun's XML database and implements its distortion, vignetting and TCA models itself, so there is no C library to build on three platforms. The database is CC BY-SA 3.0: credit it in the About screen, and share any changes to it under the same license. Linking the LGPL-3.0 C library is still an acceptable fallback, if porting its lens-matching logic turns out to cost too much. |
| UI | React, TypeScript, Vite | |
| GPU previews | WebGL2 in the webview | Needs no library. Chosen over Rust-side wgpu (readback and IPC on every keypress) and WebGPU (not in every system webview) (§9.4). |
| Parallelism | `rayon` | |
| TIFF / JPEG | `tiff`, a JPEG encoder crate | 16-bit TIFF with Deflate. |
| ICC / color | `lcms2` (Little CMS) | Builds and embeds output profiles. |
| EXIF / XMP | To be decided | Reading and writing are both needed. |
| Benchmarks | `criterion` | |

## 10. UI outline

### 10.1 Lab-mode grid (the default view)

```
+-----------------------------------------------------------------------------------+
| 2026-09 Portra 400 | C-41 | Levels: Roll | Setup: macro100 panel   14/36 accepted |
+---------------------------+---------------------------+---------------------------+
|                           |###########################|                           |
|                           |#                         #|                           |
|           13              |#           14            #|           15              |
|                           |#                         #|                           |
|                           |###########################|                           |
| D+2 C0 M-1 Y+1 K0   [ACC] | D0 C+1 M0 Y0 K0     [COR] | D0 C0 M0 Y0 K0     [AUTO] |
+---------------------------+---------------------------+---------------------------+
|                           |                           |                           |
|           16              |           17              |           18              |
|                           |                           |                           |
| D0 C0 M0 Y0 K0     [AUTO] | --                  [SKIP]| D0 C0 M0 Y0 K0     [AUTO] |
+---------------------------+---------------------------+---------------------------+
| Q/A D±  W/S C±  E/D M±  R/F Y±  T/G K±   Enter accept   = prev   X skip   ? keys  |
+-----------------------------------------------------------------------------------+
```

- The active frame (14) has a heavy outline. State badges are text labels, not just colors (NFR-ACC-01).
- On B&W rolls the readout shows only `D` and `K`.

### 10.2 Detail view (`Z`)

```
+-----------------------------------------------------------------+---------------------+
|                                                                 | Film     C-41  B&W  |
|                                                                 | Base     [pick] auto|
|                                                                 | Lab      D+2 C0 M-1 |
|                         frame 14                                |          Y+1 K0     |
|                    (fit / 100%, before/after)                   | Levels   Roll [lock]|
|                                                                 | Tone     look, exp, |
|                                                                 |          curve, sat |
|                                                                 | Color    temp, tint |
|                                                                 | Lens     flat, k1,  |
|                                                                 |          perspective|
|                                                                 | Crop     aspect, rot|
|                                                                 | Export   preset     |
|                                                                 | [ RGB histogram ]   |
+-----------------------------------------------------------------+---------------------+
| filmstrip:  [11] [12] [13] [>14<] [15] [16] [17] ...                      14/36 acc.  |
+---------------------------------------------------------------------------------------+
```

- The Lab keys (§7.2) work here too.
- `Tab` moves focus into the panel. `Esc` sends it back to the image.

## 11. Non-functional requirements

Performance targets are measured on an Apple M1-class machine or an equivalent x86 machine (8 cores, 16 GB), with 24 MP RAW files unless stated otherwise.

| ID | Requirement | Priority |
|---|---|---|
| NFR-KEY-01 | **Keyboard-first:** every P0 action can be done without a mouse. | P0 |
| NFR-PERF-01 | A keypress updates its grid tile in **< 50 ms** (p95). | P0 |
| NFR-PERF-02 | A change in the detail view updates the preview in **< 100 ms** (p95). | P0 |
| NFR-PERF-03 | Moving to the next page shows converted tiles in **< 100 ms** (prefetched). | P0 |
| NFR-PERF-04 | Embedded thumbnails for a 36-frame roll appear in **< 1 s**. Import and roll-wide auto correction finish in **< 10 s**. | P0 |
| NFR-PERF-05 | A full-resolution 24 MP export takes **< 2 s** per frame. | P0 |
| NFR-PERF-06 | An experienced user fully corrects and accepts a 36-frame roll in Lab mode in **< 5 min**. This is a usability target. | P1 |
| NFR-PERF-07 | In GPU preview mode, a keypress updates its tile in **< 20 ms** (p95), about one display frame. | P1 |
| NFR-MEM-01 | Handles RAW files of 60 MP and more, with peak memory **< 3 GB** during export. Export concurrency is limited by memory. | P0 |
| NFR-QUAL-01 | f32 throughout. 16-bit output shows no banding or posterization, and 8-bit output is dithered. | P0 |
| NFR-PLAT-01 | Runs on macOS 13+ as a universal binary, Windows 10+ (WebView2), and Linux as AppImage and .deb (WebKitGTK). | P0 |
| NFR-DIST-01 | The macOS build is signed and notarized, and the Windows installer is signed. | P0 |
| NFR-DIST-02 | Auto-update through the Tauri updater, opt-in. | P1 |
| NFR-PRIV-01 | Fully offline: no network access and no telemetry. Update checks are opt-in only. | P0 |
| NFR-REL-01 | No data loss on a crash or power cut: autosave with atomic writes (FR-DATA-03). | P0 |
| NFR-ACC-01 | Visible keyboard focus, text-based states and readouts (never color alone), UI scaling from 100% to 200%, and a high-contrast theme. | P0 |

## 12. Testing and validation

### Unit tests (fc-core)

- The math of each stage: flat-field division, base normalization, density, levels, the print curve, and the output transfer functions.
- **Step-correction invariants:**
  - `+D` lowers mean luminance, by roughly the configured step at mid-grey.
  - `+C` lowers red relative to green and blue, and the same holds for M/green and Y/blue.
  - Steps add up and undo each other: `+n` then `−n` gives back the original output, bit for bit.
  - Auto levels are unchanged by any combination of steps (FR-LVL-06).
  - The sign-inversion settings flip the direction and nothing else.
  - On B&W, C/M/Y steps don't change the output.

### Synthetic tests

- **Vignetting:** apply a known radial falloff to a flat synthetic negative. After flat-field correction, the corner-to-center density difference must be under 0.01.
- **Distortion:** apply a known k1 to a synthetic frame border. Auto-estimation (FR-LENS-06) must recover it to within 5%.
- **Roll-wide stability:** a roll of similar frames plus one extreme outlier, such as a night shot. The roll levels must move less than a set threshold when the outlier is added or skipped.

### Golden images (fc-cli)

- Reference negatives are stored in Git LFS: C-41 and B&W, several cameras including X-Trans, and a **ColorChecker shot on film**.
- `fc-cli` converts them at fixed settings and compares against stored outputs, with a ΔE2000 limit (mean ≤ 1.0, max ≤ 3.0).
- ColorChecker neutrals are checked for neutrality after auto-neutral.

### End-to-end tests

- **Keyboard end-to-end test:** Playwright/WebDriver drives the Tauri app on a 36-frame fixture roll using **only key events**. It corrects frames, carries steps over, skips, accepts and exports, then checks the saved `roll.json` and the exported files.
- **Persistence:** kill the app in the middle of a session, reopen the roll, and check that the state matches the last autosave.

### GPU preview parity

- Render each fixture tile in GPU mode, read it back with `readPixels`, and compare it with a lossless CPU render of the same state. The CPU render comes from a debug command, not the JPEG preview. Limits: ΔE2000 mean ≤ 0.5 and max ≤ 2.0.
- Run the check at step 0 and at extreme steps (D, C, M, Y and K at ±40).
- The test runs in the end-to-end suite. CI machines without a GPU use a software WebGL renderer, which checks correctness only, not performance.
- The startup self-test (§9.4) uses the same comparison on one small patch.

### Performance and CI

- `criterion` benchmarks for tile render (NFR-PERF-01), detail render, import and export. CI fails on a regression of more than 10%.
- CI matrix: macOS (arm64 and x64), Windows x64, Ubuntu LTS. It runs unit, synthetic and golden tests, plus the end-to-end suite on at least one OS.

## 13. Milestones

| Milestone | Scope | Exit criteria |
|---|---|---|
| **M0: Pipeline** | `fc-core`, `fc-raw`, `fc-io`, `fc-cli`: stages 1–10, flat-field, roll-wide levels, Lab steps passed as CLI flags | `fc-cli convert <roll> --film c41 --flat flat.NEF --steps f012:d=2,m=-1` produces TIFFs. Unit, synthetic and golden tests pass. The print-curve defaults are tuned. |
| **M1: Lab mode** | Tauri app: open a roll, correction grid, Letters and Numpad presets, accept, skip, carry-over, undo, autosave | The keyboard end-to-end test passes, and NFR-PERF-01/03/04 are met. |
| **M2: Detail and lens** | Detail view, sliders, histogram, crop and rotate, scan-setup library, perspective and k1, roll tools, levels UI, GPU preview mode | Every P0 FR in §6.2–6.8 is done. NFR-PERF-02 and NFR-PERF-07 are met, and the GPU parity tests pass. |
| **M3: Export and packaging** | Export queue, color spaces and ICC, filename templates, the export guard, signed builds for all three platforms | FR-EXP P0s are done. NFR-PLAT-01, NFR-DIST-01 and NFR-PERF-05 are met. |
| **M4: Public beta** | Remapping, shortcut overlay polish, onboarding including the flat-field guide, docs, bug bash | All P0s are done and there are no open P0 bugs. The NFR-PERF-06 usability test has been run with at least 5 users. |

## 14. Open questions

### 14.1 Decided

| Topic | Decision |
|---|---|
| Sign convention | **Print density:** `+D` darkens and `−D` lightens; `+C` adds cyan, and M and Y work the same way (§5.2). The invert toggles (FR-LAB-05) stay for people coming from labs with the opposite convention. |
| Frontend framework | **React**, with TypeScript and Vite (§9.1). |
| GPU previews | **Available as an option:** a *Preview rendering* setting of Auto, GPU or CPU, using WebGL2 in the webview. Export stays on the CPU (FR-VIEW-05, §9.4). |
| Lensfun | **Acceptable.** The chosen route is to read the lensfun database directly in Rust instead of linking the LGPL C library, which avoids building a C dependency on three platforms. Linking the library stays as the fallback (FR-LENS-07, §9.7). |
| Flat-field at import | **Recommended, not required** (FR-IMP-06). |
| EXIF/XMP content | **EXIF describes the scanning camera.** Film camera, film lens, stock and shooting date go in XMP (FR-EXP-07). |
| License | **Open source, dual-licensed MIT OR Apache-2.0**, the Rust ecosystem norm. It is compatible with the LGPL dependencies (LibRaw, lensfun) and with shipping the CC BY-SA lens database as a separate data file. |
| Roadmap after v1 | Tracked as issues: TIFF/flatbed input [#1](https://github.com/DraxNoid/film-converter/issues/1), E-6 [#2](https://github.com/DraxNoid/film-converter/issues/2), ECN-2 [#3](https://github.com/DraxNoid/film-converter/issues/3). The order hasn't been decided. |

### 14.2 Still open

1. **Step sizes.** Calibrate the defaults of 0.05 density for D and 0.025 for color against real lab scanner use.
2. **RAW coverage.** Does `rawler` cover every FR-IMP-02 format, CR3 and X-Trans RAF included, at the quality needed? If not, adopt LibRaw now (FFI build complexity, LGPL/CDDL).
3. **EXIF/XMP crate.** Which Rust crate reads and writes EXIF and XMP well enough for TIFF and JPEG output?
4. **Name.** "film-converter" is a working title.

## 15. Glossary

| Term | Meaning |
|---|---|
| **C-41** | The standard chemical process for color negative film. |
| **Film base / orange mask** | The film's support plus the orange masking dyes in C-41 film. It is visible in the unexposed rebate and is divided out in stage 4. |
| **Rebate** | The unexposed border of the film around the frames, where the edge print and sprocket holes are. |
| **Density (D)** | `−log10(transmittance)`. Higher density means less light passes through. |
| **D-min / D-max** | The film's lowest density (base plus fog) and its highest density. Not the same as the levels' `Lo` / `Hi` (black and white points), which come from image statistics. |
| **Characteristic curve** | The S-shaped relationship between log exposure and density. Stage 8 simulates a print paper's curve. |
| **CC units** | Color-compensating filter units. 5 CC is 0.05 density of one color. |
| **Print density** | Lab correction convention: `+D` means a denser (darker) print, and `+C` means more cyan in the print. |
| **Camera-native RGB** | The camera sensor's own linear RGB, before any color matrix or tone curve. |
| **Flat-field** | A frame of the bare light source (or clear film) used to divide out uneven light and lens falloff. |
| **Vignetting** | Brightness falloff toward the corners from the lens (and, in practice, the light source). |
| **Radial distortion (k1)** | Barrel or pincushion bending of straight lines, modeled by a single radial coefficient. |
| **Keystone / perspective** | Trapezoid distortion when the camera sensor isn't parallel to the film. |
| **Lab mode** | This app's keyboard-driven, fixed-step, accept-and-advance correction workflow, modeled on lab scanners. |
| **Step** | One unit of a Lab-mode correction (D, C, M, Y or K). Step 0 is the auto result. |
