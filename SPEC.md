# Halid: Product & Technical Spec

| | |
|---|---|
| **Status** | Draft |
| **Version** | 0.8 |
| **Date** | 2026-10-20 |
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
- A keyboard-driven **Lab mode**: roll-wide auto correction, then fixed-step corrections on each frame (density, contrast and saturation, and cyan, magenta and yellow), with accept and advance in Edit.
- Correct the scanning setup:
  - Flat-field for vignetting and uneven light.
  - Distortion and perspective.
  - Straighten and crop.
- Non-destructive editing, with project state saved per scan.
- A **roll library**: every roll with its film stock, format, shot dates and scan dates. It shows either as horizontal film strips or as binder sleeve pages. A roll can hold several **scans** (re-scans) and several edit **variants** per scan.
- High-quality 16-bit TIFF and 8-bit JPEG export with embedded ICC profiles.
- macOS, Windows and Linux.

### Non-goals (v1)

- E-6 slide film ([#2](https://github.com/halid-app/halid/issues/2)) and ECN-2 motion-picture film ([#3](https://github.com/halid-app/halid/issues/3)). Planned for later.
- Flatbed or dedicated-scanner TIFF input ([#1](https://github.com/halid-app/halid/issues/1)). Planned for later.
- JPEG or phone-photo input.
- Infrared dust and scratch removal. A camera scan has no IR channel.
- Controlling scanners or cameras (tethering).
- A general photo catalog or DAM (keywords, ratings, people, maps). The library is limited to rolls, scans, variants and roll metadata.
- Creative editing: exposure and white-balance sliders, tone curves, looks, and crops to other aspect ratios. The app is a converter. Its Lab steps are the only tone and colour controls, and creative work continues in Lightroom or a similar editor.
- Cloud sync, accounts, or collaboration.
- Mobile apps.
- Reproducing the color rendering of Frontier, Noritsu or any other commercial scanner. We copy the **workflow**, not proprietary color science.

## 3. Users and use cases

**Primary users**

- **Home camera-scanners.** Hobbyists and enthusiasts shooting 35mm and 120, who scan with a mirrorless or DSLR camera and a macro lens. They want consistent results quickly, without a Lightroom subscription.
- **Former lab operators and heavy shooters.** People with Frontier or Noritsu muscle memory who want the same fast, repeatable correction loop.

**Key use cases**

1. **Whole roll in Lab mode.** Import 36 frames, let the app auto-correct them, then go through the strips, nudging frames that are off and accepting the rest. Target: under 5 minutes (NFR-PERF-06).
2. **Hero frame.** Open one frame in the detail view to fine-tune levels, crop and straightening before a large print.
3. **Revisit a roll.** Reopen a roll months later with every correction and accept state intact, change the export settings, and export again.
4. **Browse the archive.** Scroll through years of rolls as film strips or binder pages, and find one by stock, shot date or scan date.
5. **Re-scan a roll.** Scan a roll again with a better setup (a new lens, light or flat-field), add it as a new scan of the same roll, and compare it with the original. Keep an alternative edit, such as a warm variant, alongside the neutral one.

## 4. User workflow

The app opens to the **library**. On first start, a welcome comes first (FR-HELP-01). The main flow runs from the library into **Lab mode**:

```
Library ─► Import (new roll, or a new scan of a roll) ─► Roll metadata ─► Scan setup (film side, flat-field)
                                                                                   │
   ┌───────────────────────────────────────────────────────────────────────────────┘
   ▼
Detect frames ─► Film type (from the stock) ─► Sample film base ─► Auto-correct
                                                                        │
                                  ┌──── Review ⇄ Edit (Lab mode) ───────┘
                                  │  Review: Enter accept ─► → next frame ─► ↓ next strip
                                  │  Z ⇄ Edit: Lab steps ─► Enter accept ─► next frame
                                  └──► Export ─► back to the library
```

1. **Import** (`Ctrl+I`, or drop a folder on the window). A scan is one folder of RAW files, one frame per file. Its frames show before it's imported, so a wrong folder is caught there (FR-IMP-01), and a roll that went in upside down is turned there (FR-GEO-12). A repeat roll imports from that step, its metadata and setup on the same page (FR-IMP-11); the first goes through the steps below. It becomes either a **new roll** or a **new scan of an existing roll** (FR-VER-01). Attaching a **scan setup**, the rig the roll was scanned with (its light and lens, its flat-field frame, the side of the film that faced the camera), is recommended but not required (FR-IMP-06). The step opens by saying so, as it otherwise reads as only the flat-field. The last-used setup is preselected, with a line that sums it up. The setup step also asks which side of the film faced the camera, showing a frame of the roll both ways (FR-GEO-03).
2. **Roll metadata.** Pick the film stock from the catalog or type a custom one, and set the format and the shot dates. The scan date is filled in from the RAW files (FR-LIB-03…06). A recipe, if you use one, is chosen here too (FR-ADJ-06).
3. **Detect frames.** The app finds the image area inside the film rebate and holder. It sets the crop and applies auto-straighten (P1).
4. **Film type.** C-41 or B&W, set from the stock's process and changeable.
5. **Sample the film base.** This happens automatically from the unexposed rebate, once for the whole scan. You can override it with the eyedropper.
6. **Auto-correct.** Roll-wide auto levels give every frame a consistent starting point, which is step 0.
7. **Review and Edit** (§5.1). Go through the roll in **Review**: accept the frames that look right (`Enter`), skip blanks (`X`), take either back (`Ctrl+Z`), and move with the arrow keys. Press `Z` to change a frame in **Edit**: correct it with the Lab step keys, carry steps over, undo; then accept it, and go on.
8. **Export** the accepted frames (`Ctrl+E`).

Edit is the **detail view** (§10.2). Besides the Lab steps it has the film base, the levels, the frame's crop and geometry, a histogram, zoom and the before/after view.

### How to shoot a flat-field frame

A flat-field frame records the combined falloff of your lens and light source, so the app can divide it out. It is optional but strongly recommended. Shoot it once per scanning setup and reuse it on every roll. This guide is also a page in the app (FR-HELP-02).

- Use the **same lens, aperture, focus distance and magnification** as the roll. Don't refocus or zoom between the flat and the roll.
- Leave the holder empty (just the light source), or put **clear, unexposed leader** in it. Clear leader also normalizes the film base.
- Expose so the brightest channel sits **just below clipping**. The app checks this (FR-LENS-03).
- **Scan the roll in manual exposure,** every frame at the same settings. A camera left to choose (aperture priority, program) exposes each frame for what it sees. Each frame is then measured against the roll's film base at its own scan exposure, from its EXIF (§8, stage 4), but a camera's settings are nominal, good to about a tenth of a stop, and a flat-field fits only the aperture it was shot at. The import says when a roll was scanned that way (FR-IMP-10).
- **Set it so the rebate sits just below clipping.** The brightest channel of the film's unexposed rebate should also sit just below clipping. An underexposed scan loses signal in the dense highlights: on the first test roll, the rebate sat about 2.7 stops under clipping. Over it, the frames' crops and deepest shadows can't be trusted, and the header says *BASE CLIPS* (FR-CONV-06).
- Shoot RAW with the same camera and settings. A slightly defocused flat is fine, even useful, because the app blurs it anyway.
- Take a new flat whenever you change the lens, aperture, magnification or light source.

## 5. Lab mode

Lab mode is the core of the product. It is modeled on how operators work lab scanners such as the Fuji Frontier. In the app it is called **Lab mode**; "Frontier" is a Fujifilm trademark and does not appear in the UI.

### 5.1 The correction strip: Review and Edit

Lab mode has two views of the open scan, and `Z` switches between them:

- **Review** (the scanning view, §10.1) is where you work through the roll. You accept and skip frames, take those back, select several, and move. **Review changes no frame's settings** (FR-LAB-20): there, the keys that would change them only say to press `Z`.
- **Edit** (the detail view, §10.2) shows the active frame as large as the window allows. **Every change to a frame is made here:** the Lab step keys (§5.2), resetting and carrying steps over (§5.3), pasting (FR-ROLL-01), and undo and redo (FR-LAB-11). The accept, skip and move keys work as in Review.

Review shows the scan as **film strips**, cut the way the negatives would be for a binder sleeve. The strip length comes from the roll's format (FR-LIB-04):

| Format | Frames per strip | A page in Strip |
|---|---|---|
| 35mm | 6 | 3 |
| 35mm half-frame | 12 | 3 |
| 120, 6×4.5 | 4 | 2 |
| 120, 6×6 and 6×7 | 3 | 3, the whole strip |
| 120, 6×9 | 2 | 2, the whole strip |
| Other | 6, adjustable | 3 when 3 divides the strip, else 2 |

- `V` cycles Review through three layouts, as does a click on the header's *Layout* readout, and the command palette chooses one:
  - **Overview:** every strip of the scan, stacked. The active strip scrolls into view.
  - **Strip:** a page of a few frames (the table's last column), as large as the window allows. On every named format a page is part of one strip, never two.
  - **Single:** one frame, as large as the window allows.
- Every frame has the same place on the strip, at its format's shape. A frame whose output has that shape (within 2%) fills its place. A frame with another shape, such as one turned to portrait or cropped square, shows whole, as large as fits, with the film either side (or above and below). The thumbnails in the library, on the roll page and in the sleeves follow the same rule, taking their shape from the thumbnail itself once it has loaded.
- `←` / `→` move by frame in both views. In Review, `↑` / `↓` move to the previous or next strip in Overview, and by a page of frames in Strip and Single. `N` goes to the next frame not yet accepted or skipped, round the end of the roll, and `Alt+N` to the next one marked CHECK CROP (FR-GEO-01).
- In Review, the **active frame** is marked **on the film edge**, with a marker and its frame number in the edge print, and a thin neutral line clear of the picture. It is never marked with a colored border around the image (§10). Edit shows it alone on the surround, with no film round it: the surround sits right next to the picture on every side there, for judging colour, and the frame panel names the frame. Past the surround, the filmstrip under it marks the frame on the edge as Review does (§10.2). Every key that acts on a frame acts on it.
- Each frame shows:
  - The **frame number**, as edge print.
  - Its **non-zero corrections**, for example `D+2 M−1`: in the edge print in Overview and Single, in the edge print's own colour (the accent stays off the film, §10), and in the caption in Strip.
  - Its **state** (*Auto*, *Corrected*, *Accepted* or *Skipped*) and its exposure in EV, in a caption under the frame, in Overview and Strip. Single has no caption, so its frame is larger: the bar says the one frame's state and EV. Until its conversion arrives, the frame shows the camera's preview (FR-IMP-03) and its caption says CONVERTING where the EV goes (in Single, the bar says *Not rendered yet*). A caption too narrow for all of it leaves out the EV first, then the notes, whole.
- A slim **header** is a row of readouts, as on a scanner's status panel: a small label over each value, space between them. They are the roll, stock, scan and variant, film type, levels mode (its tip says what Roll and Frame mean), the notes (the variant's recipe when it has one (FR-ADJ-06), *No flat-field* when there's no flat, and the like), the view (Review or Edit), Review's layout, the surround, and progress: *Accepted* "14/35", the accepted of the frames not skipped, or "35" once every frame is accepted or skipped, and *Skipped*. The view, layout and surround are menus: each names its key, which steps to the next value, and a click lists them. With too little room, the scan's details drop first, whole (the levels mode, then the scan and the stock), then the notes fold into one (*2 NOTES*) whose tip lists them, and only then does the roll's name shorten.
- **Review's bottom bar** holds readouts, as the header does. Those up to the roll navigator keep their width, so what's read on every frame stays in place:
  - The active frame's number, state and notes (CHECK CROP among them in Single, where no caption says it), and how many frames are selected (FR-ROLL-03).
  - Its non-zero corrections, in full.
  - An **exposure verdict**, such as "Looks bright · +0.8 EV", with a hint of what to try: "Try lighter in Edit (Z)", since Review changes no frame.
  - **A small RGB histogram** of the active frame, with clipping indicators at both ends. It is the first to go when the window is narrow, as the verdict says what it shows.
  - **The exposure verdict** is the core's, from a render's statistics: shadows clipping, highlights clipping, looks dark, looks bright, or balanced, checked in that order (the thresholds are in `halid-state`'s `verdict.rs`). Each but balanced comes with the steps to try, the likeliest first: lighter for shadows clipping or looking dark, darker for highlights clipping or looking bright, and less contrast too when an end clips. The core gives each step in the user's sign convention (FR-LAB-05). In Edit the hint names each step by its key in the key map in use ("Try S (lighter) or D (less contrast)").
  - **A roll navigator:** the whole roll as a mini strip, with a state tick per frame and the frames on show outlined (the strip in Overview, the page in Strip and Single), what accept strip takes. Its label says which strip or page that is, with a legend drawn with the ticks themselves, which drops whole when there's no room for it.
  - The export button: *Export…*, then an orange *Export 34*, the frames accepted, once every frame is accepted or skipped.
- **Edit's sidebar** (§10.2), on the right of the frame, holds:
  - Its tabs. The first, Lab, shows the active frame's six steps in two panels, TONE (D, K, S) and COLOUR (C, M, Y), with non-zero values highlighted. A B&W roll's shows D and K alone (FR-LAB-13). The other tabs hold the base, the levels and the frame's geometry (§10.2).
  - An RGB histogram.
  - A frame panel, pinned at the bottom, its readouts in two columns: on the left the frame's number and state, how many frames are selected (FR-ROLL-03), and the exposure readout with its hint on a line of its own; on the right, level with them, the zoom (FR-VIEW-03), the frame's corners, detected or placed, and while the full resolution loads, how far it has come. Under them the roll navigator, and the Accept, Prev steps (`=`), Skip and Reset (`Backspace`) buttons, each named in full in its tooltip by its command.
- **The end of a roll in Edit:** Edit has no export button in view, so a decision there that leaves no frame to decide says so on the status line, with the export key: "Every frame decided · ⌘E exports".
- Both views end in a **key-hint line**, and each hint can be clicked; `\` (before) is held, so its hint isn't. Edit's names undo, then after the before key the sidebar's `Ctrl+B` and the filmstrip's `V` (the filmstrip's only in a window with room for it), and leaves `Tab` out with the sidebar hidden, where it has no controls to go to. Edit's names the steps' keys only with the sidebar hidden: shown, its Lab tab's buttons print them, and the line stays the same from tab to tab, so a hint keeps its place. Shift's multiplier it always names. It names only the steps the film has, so a B&W roll's shows D and K, not C, M, Y and S (FR-LAB-13). A narrow window drops hints from the end, so Edit's lead with the steps where it names them, then the frame keys and undo, and its accept comes after them, as the frame panel's *Accept* names its key too.

### 5.2 Step corrections

The operator corrects in **integer steps** on top of the auto result. Step 0 always means "as auto-corrected", so the readout shows exactly what the operator changed. A variant's **recipe** (FR-ADJ-06), a standing correction carried from roll to roll, is part of the auto result: step 0 includes it, and the header names it.

| Control | Meaning | Default step | Range |
|---|---|---|---|
| **D** | Density (overall brightness, the way a print responds to exposure) | 0.05 print density at mid-grey (≈ ⅙ stop) | ±40 |
| **C** | Cyan ↔ red | 0.02 print density at mid-grey, in red (CC2) | ±40 |
| **M** | Magenta ↔ green | 0.02, in green | ±40 |
| **Y** | Yellow ↔ blue | 0.02, in blue | ±40 |
| **K** | Contrast (slope of the print curve at mid-grey) | ×1.05 slope | ±10 |
| **S** | Saturation (colour intensity of the positive) | 0.025 of the saturation factor (2.5%) | ±40; −40 is greyscale |

- Holding **Shift** applies coarse steps: ×4 by default, set in Preferences.
- Step sizes are user-configurable.
- **Sign convention (lab / print density, decided in §14.1):** `+D` makes the frame **darker** and `−D` makes it **lighter**. `+C` makes it **more cyan**. `+M` and `+Y` work the same way for magenta and yellow. Lab conventions differ, so a setting flips the convention for density and color independently. `+K` is more contrast and `+S` more saturation; no setting flips them.
- D, C, M and Y are measured on the print: one step moves mid-grey by its size in print density, whatever the roll's levels (§8, steps 6 and 7). A D step moves every channel alike, so it never shifts colour. K scales the print curve's slope at mid-grey and leaves mid-grey where it is (step 8), and S scales saturation in the working space (step 9). They behave the same on every frame, whatever it contains.
- They are the app's only tone and colour controls (§2).
- A B&W roll has only D and K: one channel has no colour to move or saturate (FR-LAB-13).

### 5.3 Accept, skip, carry over

- `Enter` **accepts** the active frame, whatever its state. Accepting a skipped frame unskips it. `Space` toggles the frame between accepted and open.
- **Accept strip** (`Shift+Enter`, in Review) accepts the frames on show, as one change, and moves on to the next ones: the strip in Overview, the page in Strip, the frame in Single. Its hint says which. It leaves skipped frames skipped, and says how many it accepted.
- **With several frames selected** (FR-ROLL-03), `Enter`, `Space` and `X` act on all of them, as one change, and nothing moves. Accepting leaves skipped frames skipped, as accept strip does. `Space` opens them when every one not skipped is accepted, and accepts them otherwise; `X` unskips them when every one is skipped, and skips them otherwise.
- **Accepting waits for a frame's conversion.** Accepted means seen, and a frame shows the camera's preview, captioned CONVERTING, until its first conversion arrives. While any frame an accept would take is still converting, `Enter`, `Space` and accept strip accept none of them, and the status line names those frames; once they have converted, the same key accepts them all, as one change. Later renders, after a change, aren't waited for. Skipping doesn't wait, and a frame that can't be converted (its RAW file gone or unreadable, as its notes say) doesn't either.
- **In Review**, accepting and skipping act on the active frame **in place**, with the strip in view. Moving has its own keys: `←`/`→` for frames and `↑`/`↓` for strips, so the frame on screen is the one you just decided on.
- **In Edit**, where frames are corrected one at a time, accepting moves on to the next frame, and so does a skip. Unskipping a skipped frame stays, so it can be worked on, and so does `Space`. The last frame stays where it is.
- Changing an accepted or skipped frame's steps, or any other setting of its own (its levels or geometry), opens it again: *Corrected*, or *Auto* when its steps and settings are all back at their defaults, until it is accepted again. A change to the whole variant (the film type, base, levels mode or clip points) renders every frame again but leaves their states alone. Accepted always means "an operator signed off on exactly this", so an action that changes nothing, such as `=` on a frame that already has the previous frame's steps, leaves the frame as it was. Frame detection runs on after an import (FR-IMP-04): a frame accepted before its detection came in keeps the geometry it was accepted with, and takes the detection when it is next changed.
- **Carry-over** handles runs of the same scene or light, in Edit:
  - `=` applies the **previous** frame's steps to the active frame.
  - `Ctrl+Shift+Enter` applies the active frame's steps to **every remaining frame**: every other frame that isn't accepted or skipped, before it or after.
- In Edit, `Backspace` resets the active frame's steps to auto.
- `X` marks the active frame as **skipped**, and pressing it again unskips it. Use it for fogged leader, blanks or duplicates. Skipped frames are left out of export and out of roll-wide statistics. A skipped frame keeps its brightness, so it can still be judged: it is struck out on its edge print instead (§10). A skip, like an accept, draws the frame no differently, so it isn't rendered again. When the roll's base or levels move without it, every frame renders again, and each keeps its picture until the new one has come (§9.4).
- **The analysis skips blanks itself** (FR-LAB-19): a blank frame, a fogged leader or a roll's end starts *Skipped*, marked as found by the app: its badge reads BLANK or LEADER. `X` brings it back, and once the operator has changed a frame's skip, the analysis never sets it again. A frame counts as blank when its density inside the crop spreads under 0.15 from 0.1% to 99.9%, in every channel, and its median is within 0.15 of the base (blank) or above 0.6 (fogged leader).
- When you export, the app lists any frames that aren't accepted and offers: *Export accepted*, *Export not skipped* (every frame that isn't skipped, the first choice while none is accepted), *Export all*, or *Cancel*. Only *Export all* takes the skipped frames, so a frame the operator or the analysis skipped never goes out by default. Exporting the frame on show (`Ctrl+Shift+E`) always exports it, even a skipped one.

### 5.4 Lab-mode requirements

| ID | Requirement | Priority |
|---|---|---|
| FR-LAB-01 | Lab mode has two views, switched with `Z` (§5.1). **Review** shows the scan as film strips cut by format, in three layouts (Overview, Strip and Single, cycled with `V`), and its bottom bar holds the histogram, exposure verdict and roll navigator. **Edit** shows the active frame large, and its sidebar holds the six steps' readout, the histogram, and the frame panel with the roll navigator. Under the picture, Edit's **filmstrip** shows the roll as one length of film, follows the active frame and goes to a frame clicked; `V` hides and shows it, Preferences keeps the choice, and a window too short to spare its height leaves it out. Review marks the active frame on the film edge, and so does the filmstrip; Edit shows the frame itself alone on the surround, which must sit next to the picture on every side for judging colour, and names it in the frame panel. In both, the header shows roll progress, and a key-hint line runs along the bottom. | P0 |
| FR-LAB-02 | Each frame shows its frame number (file order) as edge print, a step readout and its state (Auto / Corrected / Accepted / Skipped). | P0 |
| FR-LAB-03 | D, C, M, Y, K and S step corrections apply to the active frame as integer offsets from the auto result. They are made in Edit; in Review the correction keys only say to press `Z`. Each step is undoable. | P0 |
| FR-LAB-04 | Default step sizes are as listed in §5.2. Shift gives coarse steps, ×4 by default (×2, ×8 or ×10 in Preferences), and step sizes are configurable in Preferences. | P0 |
| FR-LAB-05 | Lab sign convention by default (`+D` darker, `+C` more cyan). Separate toggles invert the density and color conventions; K and S have none. A toggle turns the keys and the readouts round: steps are stored in the default convention, so a scan renders the same for everyone who opens it. | P0 |
| FR-LAB-06 | In Review, accept (`Enter`) and skip (`X`) change the active frame in place and never move the selection; moving is explicit (`←`/`→`, `↑`/`↓`). In Edit, accept and skip then move to the next frame (unskipping stays). Accept works from any state, including skipped, once the frame has converted (§5.3). | P0 |
| FR-LAB-07 | Editing an accepted frame's steps puts it back to *Corrected* (or *Auto* at step 0). | P0 |
| FR-LAB-08 | Skipping a frame (`X`) excludes it from export and from roll-wide statistics. | P0 |
| FR-LAB-09 | Carry-over, in Edit: apply the previous frame's steps (`=`), or apply the active frame's steps to all remaining frames, those that aren't accepted or skipped (`Ctrl+Shift+Enter`). | P0 |
| FR-LAB-10 | In Edit, `Backspace` resets the active frame's steps to auto. | P0 |
| FR-LAB-11 | Each frame has its own undo/redo history of every change, undone and redone in Edit; an accept or a skip is undone in Review too (FR-LAB-20). A change made to several frames at once (accept strip, a selection's accept or skip, apply to remaining) is undone on all of them, from any of them or from the frame it was made from. A run of one control's steps on a frame (its key held, or pressed again within a second, either way) is one change, as a slider's drag is; another change ends it. **Undo takes back the last decision:** right after an accept or skip moved the cursor on (Edit's `Enter` and `X`, accept strip), `Ctrl+Z` on the frame it moved to takes it back on the frame it was made on, the whole of a strip's, and the cursor goes back there. That holds while nothing has changed since; from another frame, or after another change, `Ctrl+Z` is that frame's own. An undo or redo says what it did, and on which frames: *Undid accept on frame 14*, *Undid D+2 on frame 15*. | P0 |
| FR-LAB-12 | An export guard lists frames that aren't accepted and offers to export the accepted ones, every frame that isn't skipped (first while none is accepted), all of them, skipped ones included, or cancel. | P0 |
| FR-LAB-13 | On B&W rolls only D and K are active. The C, M, Y and S keys do nothing and say *A B&W roll has no colour*, and Edit's Lab tab draws D and K alone: no S, no COLOUR panel, no Pick neutral or Reset colour. The core refuses a colour step and a colour reset. The C, M, Y and S a frame was given on C-41 stay, unused, and count again if its variant goes back to C-41. | P0 |
| FR-LAB-14 | Accept strip (`Shift+Enter`) accepts every frame on show that isn't skipped, as one change, once each has converted, and moves on to the next ones: the strip in Overview, the page in Strip, the frame in Single (§5.3). | P1 |
| FR-LAB-15 | A reference frame can be pinned and shown next to the strip, for matching ([#596](https://github.com/halid-app/halid/issues/596)). | P1 |
| FR-LAB-16 | The frame number is read from the film's edge print (DX/frame numbers). | P2 |
| FR-LAB-17 | Hardware controllers (MIDI, Stream Deck and similar) map to the same action IDs as the keyboard. | P2 |
| FR-LAB-18 | **Pick neutral:** sample a region of the frame that should be grey, and the app sets the C/M/Y steps that make it neutral, keeping the frame's density. It is off on B&W rolls. It replaces FR-ADJ-02's neutral picker. | P0 |
| FR-LAB-19 | **Blank frames start skipped.** The analysis finds blank frames (almost no density spread, close to the base) and fogged leader (dense and flat, with no picture) from each frame's statistics where it lies on its capture (FR-LVL-05), before the roll's levels and base are pooled, and starts them as *Skipped*, marked as skipped by the app. `X` unskips one like any skip. Once the operator has changed a frame's skip, on a variant, the analysis never changes it again, after a re-analysis or a reopen. A preference turns it off (on by default). | P1 |
| FR-LAB-20 | **Review changes no frame's settings.** It accepts, skips, selects and moves, and takes an accept or a skip back. Every other change to a frame (the Lab steps, resetting, carrying steps over, pasting, syncing a selection, its geometry) is made in Edit, and undone there. In Review their keys change nothing and say to press `Z`, Paste does the same, and the command palette doesn't offer them. Review's `Ctrl+Z` and `Ctrl+Shift+Z` undo and redo only an accept or a skip, the frame's newest change or one that just moved the cursor (FR-LAB-11); when the frame's newest change is another, they say it is undone in Edit. | P0 |

## 6. Functional requirements

### 6.1 Import

| ID | Requirement | Priority |
|---|---|---|
| FR-IMP-01 | Import a scan: one folder of RAW files, one frame per file, sorted by filename, with capture time as the fallback. It is added as a new roll, or as a new scan of an existing roll (FR-VER-01). Imported with `Ctrl+I`, a folder picker, or drag and drop. Before anything is written, the import's folder step shows what the folder holds: each file's embedded thumbnail in frame order (the negative as the camera saw it, flipped back when the emulsion side faced the camera), the flat-field candidate marked, and the files' count, camera and capture times. `F` chooses another folder, the picker opening beside the one on show. `←` / `→` (or `h` / `l`) step to the folders beside it, its parent's that hold RAW files, by name, each one's frames showing as it's reached. The app shows the files itself because the system's picker may not: Windows' folder picker shows no files. A folder is read in the background, from the moment it's chosen: its path shows at once with how many of its RAW files have been read, the folder on show before it dims, and Continue waits until it's read: `Enter` meanwhile says so, and isn't held, as what the read finds (the folder's settings, its exposures) is said before going on. Another chosen meanwhile is read instead, and nothing of the first shows; a new import stops a read under way.<br>• **Leaving the import keeps it.** Once a folder is chosen, the import left before it's imported, with `Esc` or otherwise, stays as it was: `Ctrl+I` comes back to it, at the step it was left on, with its folder and all that was entered, and leaving says so; on a roll page, `Ctrl+I` comes back to a new scan of that roll (FR-VER-01). `Ctrl+I` on the import page, a new scan of another roll and a folder dropped on the window start a new import. A finished import isn't kept.<br>• **Its page.** The roll is on the page at every step, as a sleeve: its frames in strips cut as its format's are, each numbered in the edge print as the import will number it, the flat-field written there in place of a number. The whole roll shows at once where the window has room for it, and scrolls where it hasn't. Until the import starts these are the folder's thumbnails; then the imported frames take their places as they come, one detection is unsure of written *CHECK* beside its number (FR-GEO-01). Beside the sleeve, the step scrolls above a fixed row with *Back* and the main button, which says what `Enter` will do (*Choose folder…*, *Continue*, *Choose file…*, *Start import*); under it, a key-hint line gives the step's keys. The step rail, in the page's header, doesn't reach a later step until the steps before it are done. In a step's text field, `Enter` commits what was typed and continues. A radio group takes one `Tab` stop, and so does the metadata step's Format, and the arrow keys move the choice of the group that has focus; with none focused, `↑` / `↓` (`j` / `k`) move the step's own: the roll step's, or the setup step's flat-field. | P0 |
| FR-IMP-02 | Supported formats: CR2, CR3, NEF, ARW, RAF (Bayer and X-Trans), ORF, RW2, PEF, DNG. | P0 |
| FR-IMP-03 | Thumbnails from the embedded previews appear at once. They are replaced by the converted frames once the roll's film base is known, which takes every frame's proxy (FR-CONV-02). | P0 |
| FR-IMP-04 | Proxy generation and roll analysis run in the background with progress shown. Frames can be used as soon as they are ready. | P0 |
| FR-IMP-05 | The film type (C-41 or B&W) is set at import from the chosen stock's process (FR-LIB-03), defaulting to C-41. It can be changed per variant, so a C-41 roll can also have a B&W variant. | P0 |
| FR-IMP-06 | A scan setup (the rig: its flat-field, lens distortion and film side) can be attached at import, with the last-used setup preselected. It is **recommended, not required**. The setup step opens with what a setup is: the rig the roll was scanned with, which Halid corrects every frame for, and which the next roll starts from. Under the setup's name, a line sums up what the frames will be corrected with: the setup's lens, magnification and distortion, and the side and flat-field as chosen ("Nikkor 60mm · 1.0× · mirrored · flat DSC_0001.NEF"), so a wrong setup is seen before every frame renders with it. With several setups the name is a list, with *Manage setups…* under it; with only one there's nothing to choose, so its name shows with *Change…*, which opens the library to pick or make another. The first import, with none yet, names the first setup in a field that, left empty, shows the name the setup will have: after the camera the files name ("Nikon Z 6II setup"), or "Scan setup" when they name none. The setup step shows the chosen flat-field's picture, the light it recorded as a positive, so a wrong file (a frame of the roll, say) is seen before it's used. It also asks which side of the film faced the camera (FR-GEO-03): the shiny base side, frames as shot, or the matte emulsion side, frames flipped back. Each answer shows a frame from the middle of the roll as it will come out, so the one that reads the right way round can be picked; the chosen setup's side is picked to start with, and `S` picks the other. The side chosen becomes the setup's from then on, and the setup's other scans ask about it when they're next opened (FR-LENS-02). When the flat-field's check finds fault with it (FR-LENS-03), the step says what *Start import* will do with it as it is: correct every frame with it, or, when it can't be read, keep it in the setup while the frames render without it; *Choose another file…* and *Import without one* sit beside that. With no flat-field found, in the folder or the setup, *No flat-field* is the one choice that says so, and it's chosen. Without a flat-field, import still goes ahead: a non-blocking notice links to the flat-field guide (FR-HELP-02), the roll shows a *No flat-field* badge that links to it too, and the levels statistics mask the edge falloff (FR-LVL-05). Over *Start import*, a summary says what it will import: how many frames, as a new roll by the name it will have and in its format (no name while it's only the stand-in, “Roll”, which reads like a placeholder), or as a new scan of a roll; the film side and the flat-field; and that the RAW files aren't changed, Halid keeping its work in a hidden `.halid` folder beside them. The import's notices weigh what they say by shape and weight, never colour: one that only informs (*SAME DAY*), one worth acting on while the import goes on (*EXPOSURE*, *CHECK THE FLAT*), and one that keeps Continue off (*CAN'T IMPORT*). | P0 |
| FR-IMP-07 | Roll metadata is entered at import: film stock, format, shot dates and scan date (FR-LIB-03…05). A new roll's *Name* comes first; left empty, the roll gets the default name (FR-LIB-06), which the empty field shows as the stock and dates entered so far would make it, and which the summary over *Start import* quotes. A name typed is the roll's, as the roll page's *Name* sets it. A new scan of a roll keeps the roll's name, and isn't asked one. Camera, lens and notes are optional (FR-LIB-06); at import they're labelled the film camera and lens, so they aren't taken for the scanning rig's, while the roll page keeps *Camera* and *Lens*, as its ROLL heading already says whose they are (decided 2026-12-04). A recipe can be chosen too (FR-ADJ-06). The step says once that only the format is needed then, and that the rest can be changed on the roll page. A date typed that can't be read says so as it's typed, with the form dates take ("28 Nov 2026"), and Continue doesn't go on until it reads or is cleared, so no date is dropped without a word. | P0 |
| FR-IMP-08 | Several frames in one RAW, such as a whole 35mm strip or a 120 multi-frame shot, can be split into frames. | P2 |
| FR-IMP-09 | **A folder imported before.** When the folder holds Halid settings already (FR-DATA-02), the folder step leads with whose they are, and asks what to do with them before anything changes. A folder chosen on purpose, with the picker or dropped on the window, asks as soon as it's read; one reached with `←` / `→` only says so, as a question on every folder passed would be in the way, and Continue asks. Esc leaves everything as it was, the step still saying so, and Continue asks again. Once answered, it doesn't: the folder chosen again asks again.<br>• **A scan the library doesn't have:** *Keep its settings* (↵) brings the scan and its roll back as they were, with every frame's corrections and states and its variants, and skips the other steps. *Start over* (`S`) makes it a new folder: the folder step says it's starting over and asks which way up the roll went in (FR-GEO-12), and Continue goes on as for any folder, through the steps or a repeat roll's import from there (FR-IMP-11). The import moves the settings aside to `.halid.previous` beside the RAW files, nothing deleted; the folder step and the last say so before it starts, and the roll page can bring them back (FR-DATA-08). The question names the roll, its frames, its scan date and when its settings were last saved.<br>• **A scan the library has:** it isn't imported again. *Open its roll page* (↵), or *New variant from auto* (`N`) to start its frames over, its other variants kept.<br>• **Damaged with no usable `.bak`:** only *Start over*, the settings moved aside to `.halid.damaged`.<br>• **Saved by a newer version, or unreadable:** the step says why, nothing is asked, and Continue is off (NFR-REL-02).<br>An import is never told to keep or replace settings it wasn't asked about: one that finds settings its folder didn't have when it was listed is refused, and nothing changes. | P0 |
| FR-IMP-10 | **A roll scanned at different exposures.** Each frame is measured against the roll's film base at its own scan exposure (FR-CONV-02, §8 stage 4), but the scanning camera's settings are nominal, and a flat-field fits only the aperture it was shot at (§4). When the frames' exposures differ, the folder step says so before anything is imported: the exposures they span ("1/500–1/200 s at f/5–7.1", and the ISO speeds when those differ), that each frame is evened out by its exposure only to about a tenth of a stop, and to scan in manual exposure, every frame at the same settings (§4). It's a notice: the import goes on. The exposure time, f-number and ISO speed are read from each file's EXIF with the rest of its metadata, and compared setting by setting; one a file doesn't record (a manual lens's f-number) is left out. The folder's flat-field (FR-IMP-02) is left out too: it's shot at an exposure of its own. Two settings count as the same within half a camera's smallest step (`SAME_EXPOSURE_STOPS`, `halid_state::folder`), so every step counts and EXIF's rounding (1/320 s for 1/323) doesn't. The frames differ when more than one is off the roll's exposure, each setting's median: one alone is a test shot, or a flat-field not found. | P1 |
| FR-IMP-11 | **A repeat roll imports from the folder step.** Once its folder is read, with nothing to ask of its settings or *Start over* chosen (FR-IMP-09), a setup of the library's chosen (FR-IMP-06) and a roll in the library already, the folder step holds the whole import: the roll's metadata under the folder's facts, as the metadata step asks it (FR-IMP-07), the setup on one line as the setup step sums it up, with the flat-field's check (FR-LENS-03), and over *Start import* the summary that says what it will import and that the RAW files aren't changed. `Enter` starts it, from a text field too. `S` picks the film's other side, and *Change…* (`U`) opens the setup step, from which `Backspace` and the step rail reach the roll and metadata steps; the rail's steps up to the setup can be gone to. The page says what it is, so the shorter import isn't a surprise: it's headed as a repeat roll, set up as the last, that `Enter` starts, with the steps still there one by one; and the step rail draws the steps it holds, from the folder to the setup, under one line, as being on the page rather than still to come. A first roll, with no setup or no roll in the library, goes through the steps; the library's first says so on its folder step, and that from the next a roll imports from there. | P1 |

### 6.2 Frame geometry

| ID | Requirement | Priority |
|---|---|---|
| FR-GEO-01 | Auto frame detection finds the image area inside the rebate and holder and produces a crop quadrilateral: the frame as the roll's camera exposed it, measured from the whole roll and placed on each capture by the edges that capture shows (§9.3). A frame that runs on under the holder keeps all of the picture that shows. The crop at the format's aspect is taken inside it (FR-GEO-02). | P0 |
| FR-GEO-02 | Manual crop at the format's aspect (FR-LIB-04), in the frame's own orientation (the quarter turns turn it, FR-GEO-03), always inside the picture. At the picture's edge the box stops. Moved, it keeps its size and slides along the edge. With an edge dragged, the opposite side stays on its line, and the box grows from it as far as it can, sliding along it. With a corner dragged, the opposite corner stays where it is, and the box stays on its side of it. The box only ever shows as the frame keeps it. A straighten that leaves it past the picture's edge shrinks it about its centre, and straightening back gives it back: the crop is kept as it was set, and fitted inside the picture as the frame renders. There are no other aspect ratios: other crops are creative work (§2). | P0 |
| FR-GEO-03 | Rotate by 90° (`[` / `]`) and flip horizontally (`H`). The flip comes after the quarter turns: it mirrors the picture left to right as shown, portrait or landscape. A scan setup that captures film mirrored, loaded emulsion side to the camera, flips every frame of its scans back (FR-LENS-02), and the import asks which side faced the camera (FR-IMP-06); `H` flips a frame on top of that, for one loaded the other way. `Shift+H` in Edit flips the whole scan, for a roll loaded the other way: its mirror goes the other way, the frames flipped by hand keep how they look and the rest flip, in every variant, as one change that an undo takes back. Each frame keeps its state. The library's setup the scan was made with takes the side too, so the next import starts from it; other scans keep their copies, and ask about it when they're next opened (FR-LENS-02). When a second frame of a variant is flipped by hand, the app offers it, once, with its key. `]` turns the picture clockwise as shown and `[` anticlockwise, flipped or not, and a flip never tilts or turns it. A turn shows once its picture is drawn: until then the picture on show keeps its shape, never stretched into the new one. | P0 |
| FR-GEO-04 | Manual fine rotation of ±10° in 0.1° steps, clockwise positive as shown, flipped or not. | P0 |
| FR-GEO-05 | The rebate, sprocket holes and holder are masked out of all image statistics (levels, base, neutral). | P0 |
| FR-GEO-06 | Auto-straighten from the angle of the detected frame edges. Rectifying the frame from its corners (FR-LENS-04, Auto) does this. | P1 |
| FR-GEO-07 | Crop edges can be nudged with the keyboard in crop mode. | P1 |
| FR-GEO-08 | **Crop and rotation to the selection or the roll:** the Frame tab applies the frame's crop and its straighten, quarter turns and flip to the selected frames (FR-ROLL-03) or to every frame of the variant, as one change. The crop goes as it is kept, a share of the straightened frame (§9.6), so it lands on each frame's own picture; each frame keeps its own corners. | P1 |
| FR-GEO-09 | **The edges found, for the hand:** with each frame's corners, detection finds a few lines per side of its capture that could be the frame's edge, and where the holder ends on a side it is in view (§9.3). The corners mode draws them faintly. A corner or side let go within a few screen pixels of one goes onto it: a side takes the edge's line, and the corners at its ends slide along the sides beside it. Further off, or with `Alt` held, it stays where the hand let go, and nothing moves after. `=` / `−` step the selected side to the next edge found outwards or inwards. The arrows never snap. The hand's place wins: an edge is a hint, so a wrong one costs nothing. | P1 |
| FR-GEO-10 | **Fine moves in the corners mode:** each side has a handle at its middle besides the corners', and `Tab` goes round all eight. A side moves only square to itself. The arrows move the selected corner or side a full-resolution pixel (`Shift` ten). `Ctrl+=` / `Ctrl+−` zoom the capture on the selected handle, 1× to 8×, and the view follows it only as far as keeps it in sight; zoomed, the loupe gives way. Zoomed, the part in sight comes from the capture's full resolution once the view has stayed put, the preview enlarged meanwhile. | P1 |
| FR-GEO-11 | **A frame corrected by hand teaches its roll:** a frame whose corners were placed by hand can be the frame reference for the frames to check, with the Frame tab's *Use as frame reference* (its tooltip says what it does), or, with a preference on (off by default), as its corners are applied. The frames of its run of the roll (§9.3) that detection isn't sure of are placed again at its size, and stay CHECK CROP, to be checked. A frame detection is sure of, one placed by hand and an accepted one keep their place, and so do the roll's other runs. One frame of a variant teaches: another one stops the one before, in the same change, and one undo takes either back. *Detect frame again* stops it. When the analysis is in, the app says how many frames to check it placed again. | P1 |
| FR-GEO-12 | **A roll scanned upside down:** `Shift+]` in Edit turns the whole scan 180°, for a roll loaded upside down in the holder. Every frame's picture turns a half turn, in every variant, as one change that an undo takes back, and each frame keeps its state. The turn goes under the frame's own: a frame turned or flipped by hand keeps its turns and flip, and turns with the scan. Turned twice, the scan is exactly as it was. The turn is the scan's, not its setup's: the rig is the same, only this roll went in the other way. Like the frame's own turns, it comes after the resample, so it never moves the corners or the crop, and detection, the base and the levels don't change. The import asks it too, on the folder step beside the folder's frames (FR-IMP-01), not in the setup: *As scanned* or *Upside down*, and `T` picks the other. It's asked only of a new scan: a folder whose settings are kept comes back with its scan's own turn, so a folder with settings asks it once *Start over* is chosen (FR-IMP-09), and `T` does nothing until then. The frames there turn with it, and so do the film side's pictures and the camera's previews while it imports; the summary over *Start import* says so, and the scan starts turned. It's this roll's answer: a folder beside it starts as scanned again. | P1 |

### 6.3 Lens and light corrections

**Why this matters more for negatives:** corner falloff from vignetting or an uneven light source reads to the converter as *thinner film*. Inversion then turns it into **bright corners**. Because each channel is inverted separately, the corners also **shift color**. This has to be fixed *before* inversion (§8, step 2).

| ID | Requirement | Priority |
|---|---|---|
| FR-LENS-01 | **Flat-field correction.** The flat frame is decoded, low-pass blurred so dust and texture on the light source don't imprint, normalized per channel, and divided out in linear space. This one step removes both lens vignetting and uneven light. | P0 |
| FR-LENS-02 | **Scan setups** can be reused across rolls: name, flat-field frame, lens, magnification, lens distortion (FR-LENS-05) and whether its captures are mirrored (FR-GEO-03). They are managed in a small library, opened from Preferences (*Scan setups…*, back to Preferences on `Esc`), the palette, the import's setup step, and a scan's *Change setup…* (`U` on the roll page); with none yet, it says what a setup is and how to make one. Each scan keeps a copy of the setup it was made with (§9.6), so editing or deleting a setup never changes a scan; "Change setup…" renders a scan again with another, or with its own as edited since (as a recipe chosen again is, FR-ADJ-06), and a frame flipped by hand keeps how it looks when the mirror changes. A scan whose setup was edited since it was made asks, when the user comes to it in Review or Edit (not on switching its variants), whether to use the setup as it is now or keep its own: it says what would render differently (the mirror, the flat-field, the distortion). Keeping isn't asked again until the setup's next edit; *Not now* asks next time. An edit is a change to the setup's flat-field, k1 or mirror in the library, a whole-scan flip (FR-GEO-03), or an import that says the film faced the camera the other way (FR-IMP-06); a new flat-field an import brings isn't, as each roll keeps the flat it was shot with. | P0 |
| FR-LENS-03 | **Flat-field validation.** The app warns when the flat is clipped, underexposed (brightest channel below about 25% of full scale), or doesn't match the roll's camera, size or orientation. | P0 |
| FR-LENS-04 | **Perspective / keystone correction** from the frame's four corners, detected or placed by hand with corner handles. Set per frame: Auto (rectify the frame from its corners) or Off. | P1 |
| FR-LENS-05 | **Radial distortion** as a k1 value in the scan setup (FR-LENS-02); Edit has no slider for it. A dedicated macro lens needs almost none; zooms and extension-tube setups do. | P1 |
| FR-LENS-06 | **Automatic distortion estimation:** fit k1 so the detected frame edges come out straight. | P2 |
| FR-LENS-07 | **Profile-based vignetting** from the lensfun database, as a fallback when there is no flat. It is less accurate at macro distances, because the profiles are calibrated at normal focus distances. The app reads the lensfun database directly and implements the correction models in Rust, rather than linking the C library (§9.7). | P2 |
| FR-LENS-08 | **Lateral chromatic aberration** as a radial scale per channel. After inversion, CA fringes appear in the complementary colors. | P2 |

### 6.4 Film base and conversion

| ID | Requirement | Priority |
|---|---|---|
| FR-CONV-01 | C-41 and B&W conversion modes (§8). | P0 |
| FR-CONV-02 | The film base is sampled automatically from the unexposed rebate of each frame. The roll base is the per-channel median of those samples.<br>• **Each frame's base is the roll's at its own scan exposure,** for a roll the scanning camera exposed frame by frame (FR-IMP-10). Each capture's exposure time, f-number and ISO speed are read from its EXIF, each in stops from the roll's (that setting's median over the frames). A frame scanned brighter has a brighter base by as much, and its sample is brought to the roll's exposure before the median. A setting a capture doesn't record counts as the roll's.<br>• **A roll scanned at one exposure** keeps one base for every frame, to the bit.<br>• **From EXIF, not from each frame's rebate** (§14.1). | P0 |
| FR-CONV-03 | A manual base eyedropper samples a region, not a single pixel, and can be used on any frame, the leader included. The film base shows only outside the crop, so sampling uncrops the view to the whole capture, shown as the negative, and a sample is used only from the rebate: off it, the mode bar says to move it onto the rebate. | P0 |
| FR-CONV-04 | A frame can override the roll base, for example for a frame from a different roll. | P1 |
| FR-CONV-05 | B&W source channel: luminance (the default), R, G or B, set on the roll page. | P1 |
| FR-CONV-06 | **A rebate that clips.** When the rebate right outside a frame clips in the RAW (the roll scanned too bright, §4), that frame's base is the rebate as it reads, its clipped channel at the clip level: a lower bound, never the shadows of the picture, which are denser. Where the frame itself isn't found, as a clipped rebate reads like light, the rebate is looked for just inside the holder's opening. Review's and Edit's header says *BASE CLIPS*, with how many frames clip and what to do: scan the roll again a little darker, with the rebate just below clipping. | P1 |

### 6.5 Auto levels

Auto levels set each channel's black and white points in density. Green's come from its darkest and densest pixels; red's and blue's from where the roll's greys lie, which cancels the different contrast of each dye layer and makes the greys grey (FR-LVL-07). The default is **roll-wide**. Per-frame auto levels would stretch a night shot or a snow scene toward middle grey and make frames of the same scene drift apart.

| ID | Requirement | Priority |
|---|---|---|
| FR-LVL-01 | **Roll-wide levels are the default.** Black and white points per channel come from a pooled, subsampled histogram of every frame that isn't skipped, red's and blue's then moved onto the roll's neutral axis (FR-LVL-07). **Outlier frames are left out of the pool:** a frame whose own black point lies far below the roll's median, or whose white point lies far above it, is left out of that end's pool, so one snow scene or night shot doesn't move the roll's levels. It is still rendered with the roll's levels. There is no setting for it. | P0 |
| FR-LVL-02 | **Per-frame auto levels:** a variant takes its auto levels from the whole roll (FR-LVL-01) or from each frame, set on the roll page. A frame's own neutral axis is found from the roll's (FR-LVL-07). | P0 |
| FR-LVL-03 | **Per-frame lock:** a frame's levels are Auto or Locked. Locking freezes the levels in use, so later recalculations don't change them. | P0 |
| FR-LVL-04 | Adjustable clip percentages, defaulting to 0.1% at the low end and 0.1% at the high end, from 0 to 5%. They are set for all frames in Edit's Levels tab. | P0 |
| FR-LVL-05 | Statistics sample only the picture: the roll's each frame where it lies on its capture (its corners, with the largest crop), and a frame's own (FR-LVL-02) inside its crop. How a frame is framed by hand (its crop, straightening, perspective, turns and flip) changes that frame alone: never the roll's levels, and so never the other frames. A lab sets a roll's correction from the film the same way. They mask out the rebate, sprocket holes, clipped pixels, and any edge falloff left when there is no flat-field. | P0 |
| FR-LVL-06 | Levels are computed from **uncorrected** density, so the operator's steps are never cancelled out. The roll's are recalculated when a frame's skip or corners change, a frame's own when its framing does too; the steps are kept. | P0 |
| FR-LVL-07 | **Auto neutral:** a roll's greys come out grey, however colourful the roll, with pick neutral (FR-LAB-18) as the override.<br>• **The neutral axis** is where the roll's near-neutral pixels lie in density: for each green density, the red and blue a grey has. It is a straight line per channel against green, fitted to the frames' pixels (§8, stage 7). Green's black and white points stay its percentiles'; red's and blue's are where the axis meets them, so the roll's tones don't change, only its colour.<br>• **Only pixels that could be neutral count:** a pixel weighs less the further it lies from the axis in colour, and nothing beyond about 15 colour steps, so a red bus or a blue sky can't pull it, however much of the roll it fills.<br>• **An unclear axis takes its stock's:** too few pixels near it, too few tones with them, or a slope no film has, and red's and blue's points go onto the axis of the library's other rolls of the same stock scanned with the same setup, the median of their own clear axes. A night roll has its greys only in its shadows, and its densest pixels are warm lamps, so on its own percentiles it prints blue. The camera sees each dye through more than one of its channels, so the axis is the setup's as much as the stock's. The variant keeps a copy of the axis it takes, named by its stock and setup: the scan looks the same in any library, and rolls added later don't move it. Given another stock or setup, the roll takes theirs. With no such roll, or no stock or setup, each channel keeps its own percentiles.<br>• **A frame's own levels** (FR-LVL-02) find its axis from the roll's, and keep their own percentiles when there is none near it: one frame is often mostly one subject.<br>• **B&W** has one channel, and no axis. | P1 |

### 6.6 Detail adjustments

These live in the detail view (`Z`). Every control can be reached by keyboard (FR-KEY-07).

The app is a converter, not an editor (§2): the Lab steps are its only tone and colour controls (§5.2). v0.6 retired the requirements below that duplicated them or belong in an editor.

| ID | Requirement | Priority |
|---|---|---|
| FR-ADJ-01 | *Retired in v0.6.* Exposure in EV. Brightness is the D step's job. | — |
| FR-ADJ-02 | *Retired in v0.6.* Temperature and tint, and a neutral picker. Colour is the C/M/Y steps' job, and pick neutral sets them (FR-LAB-18). | — |
| FR-ADJ-03 | Per-channel black and white point offsets on top of auto levels, linked or separate: "by hand" in Edit's Levels tab, off by default. | P0 |
| FR-ADJ-04 | *Retired in v0.6.* Contrast and tone-curve presets, and saturation. They are the K and S steps. | — |
| FR-ADJ-05 | *Retired in v0.6.* "Look" profiles (Neutral, Soft, Punchy). Looks belong in an editor (§2). | — |
| FR-ADJ-06 | **Recipes:** a named offset of the six Lab steps, carried from roll to roll, for a setup, light or stock that always needs the same correction.<br>• They form a small library of their own, like the scan setups (FR-LENS-02). At import, the recipe last used with the chosen stock is preselected, or none.<br>• The variant keeps a copy, as a scan keeps its setup's: editing or deleting a recipe never changes a roll that used it.<br>• It adds to the steps in stage 6 (§8), under the frame's own: step 0 includes it, the readout shows only the frame's own steps, and the header names the recipe (§5.1).<br>• Changing a variant's recipe changes the whole variant (§5.3): every frame renders again and keeps its state. A frame whose own steps are the recipe's, as the frame it was saved from has them, gives them up, so it gets them once; on B&W, only its D and K count. The same undo gives them back.<br>• On B&W, only its D and K apply (FR-LAB-13).<br>• The open frame's steps can be saved as a new recipe (Edit's Lab tab, the palette). The recipes dialog (the palette) chooses the selected one for the variant on show (`Enter`), renames it (`R`), gives it a frame's steps, or deletes it. A recipe takes the steps the frame's film has: from a B&W frame, its D and K, and none of the colour steps it keeps from C-41. A variant is on show when it's open in Review or Edit, or selected on the roll page; with none, `Enter` says to open a roll.<br>• The roll page's Conversion section chooses a variant's recipe, or none. Choosing the same one again, there or in the dialog, takes the library's steps as they are now; until then the variant says the library's has changed.<br>• Pick neutral (FR-LAB-18) sets the frame's own C/M/Y to make up what the recipe leaves. The plain-inversion before (FR-VIEW-01) has no recipe; the auto before has it. | P1 |
| FR-ADJ-07 | *Retired in v0.6.* An editable point tone curve. Curves belong in an editor (§2). | — |

### 6.7 Roll tools

| ID | Requirement | Priority |
|---|---|---|
| FR-ROLL-01 | Copy and paste settings between frames (`Ctrl+C` / `Ctrl+V`): the Lab steps, the levels, and straighten, rotate and flip. The crop and the frame's corners are never pasted: each frame sits in its own place on the film. | P0 |
| FR-ROLL-02 | Paste only chosen groups (`Ctrl+Shift+V`): the Lab steps, the levels, or straighten, rotate and flip. The choice is kept for the next `Ctrl+V`. | P1 |
| FR-ROLL-03 | **Select several frames** in Review: `Shift+←`/`→` extends the selection from the active frame by a frame, `Shift+↑`/`↓` by a strip, and `Shift+Home`/`End` to the roll's first or last frame. A move without `Shift`, or `Esc`, leaves one frame selected. With several selected, accept, toggle accept and skip act on all of them as one change (§5.3), a paste (FR-ROLL-01, -02) goes to every one of them, and *Sync selection* copies the active frame's settings, in the groups a paste takes, to the others; either is one change (FR-LAB-11). Both are made in Edit (FR-LAB-20): the selection stays when `Z` goes there, and Edit's frame panel says how many are selected. Export's selection is this one (FR-EXP-03). | P1 |

### 6.8 Viewing

| ID | Requirement | Priority |
|---|---|---|
| FR-VIEW-01 | Hold `\` for a before/after view: the auto result (every correction off, geometry kept), or the uncorrected inversion. Preferences chooses which. | P0 |
| FR-VIEW-02 | An RGB histogram in the detail view's sidebar. | P0 |
| FR-VIEW-03 | Zoom to fit and to 100%, plus zoom in and out in steps from 25% to 400%, and pan. 100% is the frame's full resolution. The zoom is a readout at the head of Edit's frame panel, level with the frame's number: *ZOOM − FIT · 28% +*. − and + step it, and a click on the zoom goes from fit to 100% and back, as a double click on the frame does. How far the full resolution has come (*DETAIL 40%*, *FULL RESOLUTION*) reads under the frame's corners. With the sidebar hidden, both end the frame's line. The zoom is never on the light table, so at fit the frame sits in its middle. With a pointer: a double click goes from fit to 100% at the point clicked, and back; a trackpad's pinch (or a Ctrl wheel) zooms smoothly about its point, from fit to 400%; two fingers pan when zoomed. | P0 |
| FR-VIEW-04 | Clipping warnings overlaid on the image (`P`), in neutral patterns: stripes for clipped highlights, dots for clipped shadows. | P1 |
| FR-VIEW-05 | **GPU-accelerated previews:** a *Preview rendering* preference of Auto (the default), GPU or CPU. Auto uses the GPU when a startup self-test passes and otherwise falls back to CPU. Export always uses the CPU path (§9.4). | P1 |
| FR-VIEW-06 | **Surround** setting for color-critical work: the background behind photos is black (the default), dark grey or mid grey. A black surround makes photos look lighter and flatter than they will print (§10). Review and Edit each have their own: `B` cycles the one in view, and the command palette sets either. It is kept for the session. | P1 |

### 6.9 Export

The export settings are the user's, not a roll's: one set, kept with the preferences (FR-DATA-06), which every export from any roll uses.

| ID | Requirement | Priority |
|---|---|---|
| FR-EXP-01 | 16-bit TIFF, Deflate-compressed (the default) or uncompressed, and 8-bit JPEG with a quality from 1 to 100 (92 by default). B&W rolls are written as greyscale files. | P0 |
| FR-EXP-02 | Colour spaces sRGB, Adobe RGB (1998)-compatible (the default) and ProPhoto RGB, with the ICC profile embedded. A greyscale file embeds a grey profile on its space's tone curve. | P0 |
| FR-EXP-03 | Scope: accepted frames (the default), every frame that isn't skipped (the default while none is accepted), all frames (skipped ones included), or the current selection (`Ctrl+Shift+E`): the frames selected (FR-ROLL-03), or the frame on show when only one is. The selection is exported even when it is skipped. The export guard (FR-LAB-12) shows what each choice includes. | P0 |
| FR-EXP-04 | File names come from a template of text and tokens: `{original}` (the RAW file's name, without its extension), `{roll}`, `{stock}`, `{scan}` (the scan's number in its roll), `{variant}`, `{frame}` (the frame's number on the roll), `{n}` (its place in this export), `{shotDate}` (the roll's first shot date) and `{scanDate}`. Number tokens take a width with leading zeros (`{frame:02}`), and `/` makes a subfolder. The default template is `{original}`.<br>• **Every name is lowercase, with underscores:** in each folder and file name, any character outside `a–z`, `0–9` and `_` becomes `_`, runs of `_` become one, and none are left at either end. "Portra 400 · Aug 2026" in a name is `portra_400_aug_2026`, and dates read `2026_08_12`.<br>• Names that clash within one export get `_2`, `_3`.<br>• **Existing files are never overwritten silently.** A setting decides: Keep both (the default: the new file gets `_2`, or the next free number), Skip, or Replace. Before Export is pressed, the dialog says how many of the files are there already and what will happen to them, and names the setting whenever it isn't Keep both.<br>• A template with an error (an unknown token, a brace left open) says what and where, and exporting waits until it's fixed. | P0 |
| FR-EXP-05 | A background export queue with progress and cancel. The app stays usable while exporting.<br>• Exports run one at a time, in the order they were started. Each takes its frames, their names and the settings when Export is pressed, so a later change never alters it.<br>• Cancelling keeps the frames already written. A waiting job is removed at once; a running one is cancelled from the queue by pressing `Backspace` twice, since it can't be taken up again.<br>• A job that ends with frames not written, failed or cancelled, offers to export just those, with its own names and settings, from the queue and from its toast: a second export of the roll would make `_2` copies of the frames already there.<br>• A frame that can't be written (a full disk, a folder that can't be written to, a RAW file gone) is reported with its reason, and the others go on.<br>• Quitting while an export runs asks first, however the app is asked to quit: its Quit, closing its window, or on macOS the Dock's Quit, logging out or AppleScript. | P0 |
| FR-EXP-06 | Output size: full resolution, or a long edge from 500 to 20000 px. | P1 |
| FR-EXP-07 | Metadata, inside each file (a TIFF's tags, a JPEG's APP segments; no sidecar), unless the export settings' *Metadata* is off (it's on by default):<br>• **EXIF describes the scanning camera.** Make, Model, lens and the scan exposure are carried over from the source RAW. `DateTimeOriginal` (and `DateTimeDigitized`) is therefore the **scan** time, so photo apps file a roll on the day it was scanned (decided 2026-10-28). Nothing else is copied: no serial numbers, owner or location.<br>• **Roll metadata (FR-IMP-07) goes in XMP:** film stock, process, box speed, format, shot dates, film camera, film lens and notes, with the roll's name and the frame's number, in Halid's namespace (`halid:`, `https://github.com/halid-app/halid/xmp/1.0/`). The film stock is also added to the keywords (`dc:subject`) so other apps can read it. The shot dates aren't written as a capture date (`photoshop:DateCreated`), which apps would read against the scan time.<br>• The film camera is **never** written into the EXIF Make/Model fields. | P1 |
| FR-EXP-08 | **Export presets:** named sets of every export setting, kept in the config directory (FR-DATA-06), made from the settings in use. Choosing one, in the Export tab or the export dialog's settings, sets them all. A setting changed afterwards marks the preset as changed, and it can be saved again or as a new one.<br>• The preferences name the preset chosen last; choosing none leaves the settings as they are.<br>• The presets dialog (the Export tab's Presets…, the palette) chooses the selected one (`Enter`), renames it (`R`) or deletes it; deleting leaves the settings in use as they are. | P1 |
| FR-EXP-09 | Linear DNG positive output. | P2 |
| FR-EXP-10 | **Destination:** a folder named `export` in the scan's folder (the default), or one folder the user chooses, which is remembered. When the scan's folder can't be written to (a read-only drive), the export asks for a folder, and says that every later export goes there too until the destination is set back. | P0 |

### 6.10 Persistence

| ID | Requirement | Priority |
|---|---|---|
| FR-DATA-01 | Editing is non-destructive. RAW files are never modified. | P0 |
| FR-DATA-02 | Each scan's state is saved in its folder, in a hidden folder beside the RAW files: `<scan>/.halid/scan.json` and one `<scan>/.halid/variants/<id>.json` per variant, each with a `schemaVersion` field. It is hidden on every platform, with the hidden attribute on Windows. If the folder is read-only, the app falls back to its data directory, keyed by the scan's path, and the scan says where its settings are kept. The library index is `library.json` in the app's data directory (§9.6). | P0 |
| FR-DATA-03 | Autosave: debounced to about 500 ms, and written atomically (write a temp file, then rename). Each save keeps the file it replaces as `<name>.bak`. On Windows, a rename refused because another program has the file open for a moment (a virus scanner, the search indexer) is tried again first, so the folder isn't taken for a read-only one (FR-DATA-02). | P0 |
| FR-DATA-04 | Reopening a scan restores all state of each variant: steps, accept and skip states, levels, geometry, adjustments, and the strip position. | P0 |
| FR-DATA-05 | Older schema versions are migrated forward automatically. | P0 |
| FR-DATA-06 | Scan setups, recipes (FR-ADJ-06), export presets (FR-EXP-08), the key map (FR-KEY-06) and preferences are stored in the app's config directory. | P0 |
| FR-DATA-07 | **Renamed and missing RAWs.** A frame is matched to its RAW file by name, then by size and capture time, so a RAW renamed outside the app keeps its settings. A RAW that's gone keeps its frame and settings, and the frame shows as missing. | P1 |
| FR-DATA-08 | **Earlier settings come back.** Settings that starting over moved aside (`.halid.previous`, or `.halid.damaged`, numbered when the name is taken) are a scan's earlier settings. Its card on the roll page has a *Bring back settings from <day>…* button for each that can be read (the time too when two were set aside the same day); it asks first, saying their roll, their frames and when they were last saved, then puts them back: the scan's own settings are moved aside in their place, nothing deleted, so they can come back the same way, and the scan the earlier settings are takes its place in the library, in its own roll. A roll left with no scans goes. Settings that can't be read, or that are another library scan's, don't come back. | P1 |

### 6.11 Library

The app opens to the library: every roll the user has imported, with its metadata. The library **points to folders where they already are**. RAW files are never moved, copied or deleted.

| ID | Requirement | Priority |
|---|---|---|
| FR-LIB-01 | The app opens to the library. Each roll shows its pick (FR-VER-03) as thumbnails, with its name, stock (unless the name says it already, as a default name does), format, shot dates, camera (when another roll shot that day came from another camera, whatever its case or accents), number of scans and progress ("36 accepted"). Rolls not converted yet show the embedded previews. | P0 |
| FR-LIB-02 | Rolls point to scan folders in place. The library index is `library.json` in the app's data directory, with `schemaVersion` and atomic writes. Removing a roll or a scan from the library never deletes files. | P0 |
| FR-LIB-03 | **Film stock**, in either of two ways:<br>• Pick from a built-in catalog (manufacturer, name, ISO, process, formats), searchable as you type. The catalog ships as data with the app.<br>• Enter a custom stock, with its process and ISO, which is saved for reuse.<br>Choosing a stock sets the default film type from its process. ECN-2 stocks convert as C-41, with a notice ([#3](https://github.com/halid-app/halid/issues/3)). | P0 |
| FR-LIB-04 | **Format:** 35mm, 35mm half-frame, 120 at 6×4.5, 6×6, 6×7 or 6×9, or other. It sets the frames per strip (§5.1), the sleeve layout (FR-LIB-08) and the crop's aspect ratio (FR-GEO-02). | P0 |
| FR-LIB-05 | **Dates:**<br>• Shot dates on the roll: an optional start date and end date (a single day or a range).<br>• A scan date on **each scan**, filled in from the scanning camera's earliest EXIF `DateTimeOriginal` in the folder, and editable. | P0 |
| FR-LIB-06 | Film camera, film lens and notes. A new roll's camera and lens start empty, and the ones on earlier rolls in the library are offered as you type, most recent first, at import and on the roll page; the lenses used with the camera typed come first, a name one letter off what's typed (from four letters) is offered after those that contain it, so a slip like "Leice" still finds "Leica M4-P", and anything else can be typed. Nothing about a new roll is made up: its stock and shot dates start empty too. Its format can't start empty, as it crops every frame (FR-LIB-04): it starts as the last roll's, the one added to the library last, or 35mm for the library's first, and until one is chosen the import says which ("From your last roll, Portra 400 · Aug 2026", or "Not chosen yet"), so it's a starting point the photographer sees, not a fact about the roll it made up. The roll name defaults to the stock plus the shot date (for example "Portra 400 · Aug 2026"), the stock named without its maker unless that leaves only a code ("CineStill 800T · Sep 2026"), with the day and the roll's place among those shot that day when there are others ("Portra 400 · 12 Aug 2026 · 2"). It can be given at import (FR-IMP-07) and edited on the roll page, and doesn't change with the stock or dates. A roll named at import still takes its place among the rolls shot that day. | P1 |
| FR-LIB-07 | **Strips layout:** every roll as a horizontal film strip of its frames that scrolls sideways. Rolls stack vertically, newest first. A strip that runs past the view fades out at that edge. The selected roll stands out on a lighter band, its line and its strip, its name in white; the others' names are grey. | P0 |
| FR-LIB-08 | **Sleeves layout:** every roll as an archival sleeve page from a binder, with its strips laid out in rows (§5.1 lengths). Every page's film is drawn at one height and each page is as wide as its film, so a 120 page is narrower than a 35mm one; pages fill each row left to right, as many as fit. Each is captioned on two lines: the roll's name, then its shot dates and, when other rolls were shot the same day, its place among them ("2 of 2", counted over the whole library, whatever a search or filter leaves out), with its progress. Opening a roll shows its page full size. `V` switches between strips and sleeves. | P0 |
| FR-LIB-09 | Sort by shot date (the default), scan date, stock or name. `S` steps through them, and the header's *Sort* lists them. | P0 |
| FR-LIB-10 | Filter by stock, process and format (and status, camera and shot year), and search by name, stock, camera, lens and notes. A camera is one whatever its case, accents or spaces at the ends. The filters' row shows when asked for (`f`, or the header's *Filter*, which counts the filters on) and while a filter is on. An empty library's header shows only its name: there is nothing to lay out, sort, search or filter yet, and the page's own *Import a roll…* is the one to press. | P1 |
| FR-LIB-11 | **Offline scans.** When a scan's folder is missing (for example, a disconnected drive), the roll shows an *Offline* badge and its cached thumbnails, and its metadata can still be edited. It says only what the app knows: the folder isn't found, or, when the topmost folder of its path that's gone is a drive's own (where macOS, Linux or Windows put a drive), the drive isn't connected. Rolls gone with one place, a drive or a folder that held more than one of them, are said once: one banner above the library's list names the place and how many rolls, with one "Locate…", and their rows say only OFFLINE and where ("on ARCHIVE-02"). The drive connected again brings them back when the window next has focus. "Locate…" relinks a moved folder, and the other offline scans that moved with it; Review has it too, on a banner over the frames in each layout. A scan back online, found again or relinked, is analysed again: frames that couldn't be read while it was gone are read then. | P0 |
| FR-LIB-12 | **Portability.** Every scan folder carries its roll's ID and a copy of the roll's metadata, so adding folders to a new or rebuilt library restores the rolls and groups their scans. A flat-field file kept in the scan's folder goes with it, to another place or another computer, and one in a folder near it is found again on a computer that mounts the share elsewhere (§9.6). | P0 |
| FR-LIB-13 | **Roll page:** the selected variant first, its frames as a strip with its name, whether it's the pick and how far it is ("34 accepted · 2 skipped"), and under it its conversion settings (process, the B&W source channel, and auto levels from the whole roll or each frame), headed with its name; then its scans and their variants, each with how far it is and whether its scan is offline or can't be read, the roll's metadata form, and the actions from §6.12. Open and Export act on the selected variant. Two of the roll's details reach its frames too, as facts about the film rather than changes to a frame: a new format renders every frame with its crop at the new aspect (FR-LIB-04), each crop kept as it was set, so the old format gives them back; and a stock of another process moves the variants on the old one's film type to the new one's (FR-LIB-03, FR-IMP-05), and says how many moved. A frame's undo doesn't reach either. | P0 |
| FR-LIB-14 | **Months.** Sorted by shot date or scan date, the rolls sit under a heading for each month ("AUG 2026 · 3 ROLLS"), newest first, in both views, with the rolls without that date last. Rolls shot on the same day sit closer together. `[` and `]` go to the month before and after, and the command palette has "Go to Aug 2026" for every month. A long library (more than ten rolls over two months or more) has a rail down its right edge: the years, a mark for each month and where the view is. Pointing at it names the month, and a click or a drag goes there. A month gone to starts at the top of the view. | P1 |

### 6.12 Scans and variants

A **roll** is the physical film. A **scan** is one scanning session of it: a folder of RAW files. A **variant** is one set of corrections on a scan, like a virtual copy.

| ID | Requirement | Priority |
|---|---|---|
| FR-VER-01 | A roll has one or more scans. Each scan has its own folder, scan date, scan setup and variants. "New scan" (`Ctrl+I` on a roll page) imports another folder as a scan of the same roll. Scans are numbered from the oldest by scan date, the undated last ("Scan 1"), the same on the roll page and in the export. | P0 |
| FR-VER-02 | A scan has one or more variants. Each variant has its own film type, base, levels, Lab steps, accept and skip states, and geometry. A new variant is either a duplicate of the current one (`Ctrl+Shift+D`) or starts from auto (`N`). Variants can be renamed (`R` or `F2`) and deleted. | P0 |
| FR-VER-03 | One scan and one of its variants is the roll's **pick** (`P` on a roll page). The library shows it, and it is the default for export: the library exports it, and the roll page starts on it, then exports the variant selected. | P0 |
| FR-VER-04 | Frames are matched across scans by frame number, so switching scans keeps you on the same frame. | P1 |
| FR-VER-05 | Side-by-side comparison of the same frame in two scans or two variants. | P2 |

### 6.13 Help and diagnostics

Nothing here sends anything anywhere by itself (NFR-PRIV-01): what leaves the machine, the user sends.

| ID | Requirement | Priority |
|---|---|---|
| FR-HELP-01 | **A first-run welcome,** shown once, on a first start (a library with no rolls), and reopened from Help. It says what the app does, and that it never moves or changes the RAW files; that it's keyboard-first, with `?` for the keys; offers the key preset (Letters or Numpad); says why a flat-field helps, with the guide; asks whether to tell you about new versions (NFR-DIST-02); and says that it works offline. | P1 |
| FR-HELP-02 | **The flat-field guide** (§4) is a page in the app, opened from Help, from the import's no-flat notice and from the *No flat-field* badge (FR-IMP-06). | P0 |
| FR-HELP-03 | **Help and About on every platform:** the version, the licences (the third-party notices), the flat-field guide, the shortcuts, the welcome, *What's new* and *Check for updates…* (NFR-DIST-02), reached by key (`⌘?` on macOS, where `F1` needs Fn; `F1` elsewhere), which leads every page's key-hint line so it's found, from the command palette and, on macOS, from a Help menu, where *Halid Help* has the same `⌘?`. On macOS the application menu has *About Halid* and *Check for Updates…*, where Mac apps keep them. macOS also gets a Window menu (minimise, zoom, full screen, close). | P0 |
| FR-HELP-04 | **A log file** in the app's log directory, kept to a few rotated files: start-up, errors and their reasons, panics, and the time of each accept. It stays on the machine. | P0 |
| FR-HELP-05 | **Report a problem:** *Copy diagnostics* (the version, the OS, the GPU self-test's result and renderer, the open scan's camera, and the log's path), and a link that opens the issue tracker's new-issue page in the browser, with the diagnostics in it, only when asked. The app can open no other page. | P1 |

## 7. Keyboard shortcuts

The app is keyboard-first (NFR-KEY-01). Each shortcut triggers an **action ID**, for example `lab.density.increase` or `frame.accept`. Key maps are data, so presets, remapping and hardware controllers (FR-LAB-17) all share the same actions, and the hints, the shortcut overlay, the command palette and the buttons' key labels are all made from the key map in use.

### 7.1 Keyboard requirements

| ID | Requirement | Priority |
|---|---|---|
| FR-KEY-01 | Keys match on **physical position** (`KeyboardEvent.code`), not the typed character, so the correction block sits in the same place on QWERTY, AZERTY and QWERTZ keyboards. | P0 |
| FR-KEY-02 | Two built-in presets: **Letters** (the default) and **Numpad**. | P0 |
| FR-KEY-03 | `?` opens a shortcut overlay for the active key map and context: the keys of the page, dialog or mode in use come first, then the rest. It can be searched, by action or by key. Key caps read as the platform writes them (⌘ ⌥ ⇧ ⌃ on macOS), and each key's caps stay together on one line, with "/" between a row's keys. An action each place runs as its own (undo in Edit, Review and the library) is one row while its keys are the same everywhere, and a row for each place, saying where, once a key is changed in one of them (FR-KEY-06). | P0 |
| FR-KEY-04 | Holding a correction key repeats at the operating system's key-repeat rate. Actions apply immediately, but renders are coalesced so the preview always shows the latest state and never builds a backlog. | P0 |
| FR-KEY-05 | Focus model: text fields capture keys while they are focused, and `Esc` leaves the field, sending focus back to the image or list so the correction keys work again; in a dialog, to the dialog, whose own keys work again (§7.4). While an input method is composing (Japanese or Chinese, say), its keys are its own: `Enter` confirms the word and `Esc` drops it, and neither leaves the field. | P0 |
| FR-KEY-06 | **Remapping:** any action of a page, a mode, a dialog or everywhere can be rebound, in Preferences' Keys, by pressing the new key; a focused control's, a picker's, the palette's and the Keys dialog's own keys stay. The user's changes are kept apart from the preset they change, per preset (`keymap.json`, FR-DATA-06), so a preset's later changes still reach the rest. A change follows its action when a later version binds it in another place, unless the action is bound in more than one, where the place saved with it says which. A correction key's change carries its coarse step, its focused-control silence and its reminder in Review with it. A key taken where it would be looked up with the action's is refused, naming the action that has it, and so are the native menu's keys on macOS, the clipboard's, and `Shift` on a correction key (its coarse step). One action goes back to the preset at once; all of them after a question that says how many changes go, and that the other preset's stay. Key maps can be exported and imported. An import replaces every key the user has changed, for both presets, with the file's: with changes to lose, it asks first, saying how many go and how many come in. It keeps what this version can take, and names what it leaves out. | P1 |
| FR-KEY-07 | Every detail-view control can be reached with `Tab` / `Shift+Tab`, which go round the open tab's controls, the Lab tab's step buttons included (§10.2). Elsewhere (the roll page's Conversion, Export's settings, Preferences, Welcome's keys) a control is one `Tab` stop among the page's or the dialog's, and `Tab` carries on past it. `↑` / `↓` adjust the focused control, and holding `Shift` gives coarse steps. They stop at its ends, as a slider's do: `↑` picks a choice's next option and `↓` the one before, never going round from the last to the first, so a stray `↓` never turns 100% into 200%; a toggle's options are its default, then the other. On a choice, `Enter` or `Space` picks the next option and `Shift+Enter` the previous one, and these go round. `Backspace` resets the control, and `Esc` sends focus back to the image, or in a dialog to the dialog (§7.4). While a control has focus, the correction keys are ignored. | P0 |
| FR-KEY-08 | Key hints use the viewer's real layout labels where the Keyboard Map API exists (WebView2 on Windows). Elsewhere a layout picker in settings chooses the labels. | P1 |
| FR-KEY-09 | **The command palette** (`:` or `Ctrl+K`): every command that applies where you are and would run now (*Sync selection* only with several frames selected), found by typing part of its name or another word for it (*keyboard*, *shortcut sheet*), with its key from the key map. A command has one name, its title, in the palette, the menus and the shortcut sheet; an entry that carries a value says it (*Sort by shot date*, *Remove Harbour from library…*). It also reaches every command that has no key (Locate…, the setups, a surround, a roll by name, the UI's scale, *Detect frame again*, a damaged scan's *Start over…*), except a dialog's own buttons, which Tab reaches inside it, and Copy and Paste, the clipboard's keys. With nothing typed it lists what the page offers, then Preferences and Help; when nothing matches, it says so. Its commands for a roll act on the roll on show: on the library, the selected one, as Export does. | P0 |
| FR-KEY-10 | **`Tab` is for the view's inputs:** its text fields, choices, sliders and controls, and lists. A row of options is one stop, not one per option: `↑` / `↓` move its choice (the roll page's *Format* and *Shot on*, a custom stock's *Process*, a setup's *Mirrored*), or its own keys do (the import's radio groups and *Format*, the export dialog's). The buttons of a page's header, its menus that a key steps through (the library's layout, Review's view, layout and surround), the import's step rail and the key-hint line aren't `Tab` stops: they can be clicked, and what they do has a key or is in the command palette. An input in a header is one (the library's sort and search). A page opens with focus in its view, so its first `Tab` goes to the view's first input, not to the top of the window. Review has no inputs, so `Tab` has little to do there: its frames move with the arrows. A dialog's buttons are stops, as that's how *OK* and *Cancel* are reached. | P1 |

### 7.2 Correction block (Letters preset, the default)

`+` is on the top row and `−` on the home row. The left hand holds TONE and the right hand COLOUR, as in Edit's Lab tab (§10.2).

| | D (density) | K (contrast) | S (saturation) | | C | M | Y |
|---|---|---|---|---|---|---|---|
| **+** | `W` | `E` | `R` | | `U` | `I` | `O` |
| **−** | `S` | `D` | `F` | | `J` | `K` | `L` |

- Hold `Shift` with any of these for coarse steps: ×4 by default (FR-LAB-04).
- In Edit, `J`, `K` and `L` are colour keys, `H` flips the frame and `Shift+H` the whole scan, and `G` (grey) picks neutral (FR-LAB-18). In Review, `h`, `j`, `k` and `l` move, like the arrow keys, and the correction and geometry keys only say to press `Z`.

### 7.3 Numpad preset

This lets one hand do everything, like a dedicated correction keypad.

| | D | C | M | Y | K | S |
|---|---|---|---|---|---|---|
| **+** | `Num 7` | `Num 8` | `Num 9` | `Num +` | `Num *` | `Num .` |
| **−** | `Num 4` | `Num 5` | `Num 6` | `Num −` | `Num /` | `Num 0` |

`Num Enter` accepts. All other keys stay as in the Letters preset: `Backspace` resets the frame and `X` skips it.

### 7.4 The default map

Every key is a binding in the key map, `ui/src/keys/keymap.ts`: in a context, a key runs a command. The shortcut overlay (`?`, FR-KEY-03) shows them all for the key map in use, and the command palette (FR-KEY-09) shows each command's. Copy and Paste aren't bindings: they are the clipboard's keys, which on macOS are the native menu's (`app/menu.json`). Quit's `Ctrl+Q`, Preferences' `Ctrl+,` and Help's `Ctrl+?` (`⌘?`) are the menu's on macOS too (*Quit*, *Preferences…*, *Halid Help*), and bindings as well, for Windows and Linux, which have no menu bar; the menu and the binding run the same command. Help's key on the hint line is `⌘?` on macOS and `F1` elsewhere, and each platform keeps the other one working. This section keeps the rules the map follows.

The contexts are **Review** (the scanning view, §5.1), **Edit** (the detail view, `Z`), **Library** (§6.11), **Roll page** (FR-LIB-13) and **All**. Edit's modes (§10.2), the sleeve page, the dialogs, the pickers and a focused control have keys of their own.

- **No key has two meanings within the same context.** In Edit's modes, `Enter` applies and `Esc` cancels; `Enter` never accepts the frame there, and the correction keys are off.
- **Moving is the same everywhere.** A list that isn't typed into moves with `↑` / `↓` or `j` / `k`, and a strip or a set of pages with `←` / `→` or `h` / `l`. In Edit, `h`, `j`, `k` and `l` aren't moves: they are the correction block's and the flip's (§7.2).
- In Review and Edit, `N` goes to the next frame still to decide (not accepted or skipped), and `Alt+N` to the next marked CHECK CROP, round the end of the roll, in both presets. When there is none, the status says so.
- **In Review, no key changes a frame** (FR-LAB-20). The correction keys, `Backspace`, `Ctrl+Backspace`, `=`, `G`, `Ctrl+Shift+Enter`, `Ctrl+Shift+V`, the geometry keys (`C`, `Shift+C`, `[`, `]`, `Shift+H`, `Shift+]`) and Paste only show a reminder that changes are made in Edit (`Z`, §5.1). Undo and redo take back only an accept or a skip. Copy works in Review and Edit.
- **A key belongs to its context.** Where a key is bound, it means that binding's command and nothing else: when the command can't run (there is nothing to undo, no rolls to move through), nothing happens, and the key doesn't reach the context around it.
- In Edit, undo and redo (`Ctrl+Z` / `Ctrl+Shift+Z`) act on the active frame's own history, or, right after an accept or skip moved on, on that decision (FR-LAB-11); in Edit's modes, on the mode's own steps (§10.2), and only while there is a step to undo or redo; in Review, on an accept or a skip alone (FR-LAB-20). On the library, the sleeve page and the roll page they act on the library's: a deleted variant comes back (§9.3). The import and the dialogs have none.
- **Deleting and removing ask first:** a variant, or a roll or a scan taken out of the library, in a dialog; a recipe or an export preset, with a second `Backspace`.
- `Ctrl+D` / `Ctrl+U` scroll half a page down or up. In the library and Review's Overview the selection moves with it: it stays while it is still on screen, and when it scrolls off, it jumps to the top row (`Ctrl+D`) or the bottom row (`Ctrl+U`). In Review the frame keeps its place in the strip.
- `Esc` works from the inside out. It first closes a picker, then leaves a text field or a control, or lets go of a button reached with the keyboard. In a dialog, focus stays in the dialog, whose keys work again, and the next `Esc` closes it. A dialog's button doesn't let go: `Esc` is its *Cancel*, and closes the dialog at once, as it does where the dialog put the focus as it opened, until the focus moves (Preferences' first control), and in the command palette's field, which is the palette. In a mode, `Esc` on a control or a button cancels the mode. Then it closes a dialog, the sleeve page or the command palette, cancels a mode, or leaves one frame selected (FR-ROLL-03). Otherwise it goes back to the page you came from, because the app keeps a history of the pages you visit; with nowhere to go back to, it does nothing. The import isn't one of those pages: once it opens a roll, or is left, `Esc` goes back to where it was started, and never to the page already on show. `Ctrl+[` steps up one level (Edit → Review → roll page → library), and `Ctrl+L` goes to the library.
- **Closing a dialog gives focus back** to where it was before the dialog opened, so `Tab` and a focused control carry on from there. A dialog opened in another's place (Keys from Preferences) takes focus itself, and it goes back once the last of them closes.
- While a text field has focus (on the roll page's metadata form, for example), it receives the keys, the clipboard's included (FR-KEY-05).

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
 4  T_c   = I''_c / B_c                                   B = the frame's film base RGB (sampled in uncropped coordinates)
 5  D_c   = −log10(max(T_c, ε))                           negative density above base
 6  Δ_c   = s_D·d + s_col·k_c                             k_R = c, k_G = m, k_B = y   (Lab steps, print density at mid-grey)
 7  N_c   = (D_c − Lo_c) / (Hi_c − Lo_c) − Δ_c / g         Lo/Hi from UNCORRECTED D_c (roll or frame); g = print slope at mid-grey
 8  P_c   = print(N_m + 1.05^k·(N_c − N_m); γ, N₀, Dp_range)   linear positive   (K about mid-grey)
 9  RGB   = sat(M_cam→2020 · P;  1 + s_S·s)                          linear Rec.2020 working space   (S step)
10  out   = OETF(M_2020→export · RGB)                     encode to sRGB / Adobe RGB-compatible / ProPhoto, 8 or 16 bit
```

**Notes by stage**

1. **Decode.** Subtract the black level, scale to the white level, and demosaic. X-Trans (Fuji RAF) needs its own demosaic. Proxies use a fast 2×2 (Bayer) or 3×3 (X-Trans) "superpixel" reduction. Full resolution (export, and Edit's views at 100% and beyond) uses rawler's PPG demosaic for Bayer and Markesteijn's for X-Trans.
   - **No camera tone curve and no as-shot white balance.** Stage 4 divides each channel by the film base, which cancels any per-channel gain. The camera's white balance therefore makes no difference, and multiplying by 1 on every channel keeps the math simple.
   - Pixels that clip in the RAW (seen through sprocket holes, for example) are flagged in a mask.
2. **Flat-field.** This must come before inversion (see §6.3). If the flat was shot through clear leader, `B ≈ 1` after this stage, and the flat has normalized the film base as well.
3. **Geometry.** Do the resampling once, on linear data. The film base and the rebate mask are sampled in **uncropped** coordinates, because the rebate lies outside the crop.
   - k1 comes from the scan's copy of its setup (FR-LENS-05), and so does its mirror (FR-GEO-03): a mirrored scan's output is flipped back, with the frame's own flip on top. Like the frame's flip, it comes after the resample, so it never moves the corners or the crop. A scan turned upside down (FR-GEO-12) adds a half turn to every frame's own quarter turns, the same way.
   - The frame's corners are rectified to a rectangle when its perspective is Auto (FR-LENS-04). With Off, the best-fitting rotated rectangle is used, so the rotation is still corrected.
   - The crop has the format's aspect (FR-GEO-02).
4. **Base normalization.** Dividing by the base removes the orange mask. `T` is transmittance relative to clear film base.
   - The base is the roll's at the frame's own scan exposure (FR-CONV-02): `B = B_roll · 2^e`, with `e` the frame's exposure in stops from the roll's, from its EXIF. A manual base (FR-CONV-03) is the base at the exposure of the frame it was sampled from, and every frame's follows from it the same way. On a roll scanned at one exposure, `e` is 0 for every frame.
5. **Density.** `D` is ≈ 0 at the film base (scene shadows) and rises toward the highlights.
6. **Lab steps.** Negative density maps to positive brightness, so **lowering** it darkens the positive:
   - `+d` lowers every channel, so the positive gets darker.
   - `+c` lowers red. The positive has less red, which means **more cyan**, just like adding cyan to a print.
   - Cyan dye absorbs red, magenta absorbs green and yellow absorbs blue. That is why each color step works on the complementary channel.
   - The step sizes are print density at mid-grey (18% reflectance): `s_D = 0.05` (≈ ⅙ stop) and `s_col = 0.02` (CC2) by default (FR-LAB-04).
   - Stage 7 turns them into a shift of `N`, through `g`, the standard print curve's slope at mid-grey (≈ 3.1 with the defaults below). So a step means the same on every roll and in every channel. In the negative's density, a step would grow as a channel's levels narrowed: a roll's red, green and blue ranges differ, so a D step would shift colour too.
   - K changes the curve, not `g`: on a harder curve a step moves mid-grey further, as an exposure change does on harder paper.
   - Steps are stored in this convention. The sign-inversion settings (FR-LAB-05) don't enter the render: they flip what a key does to `d` and/or to `c, m, y`, and how those steps read.
   - The step sizes do enter it: they are the user's preferences, and new ones render every frame again.
7. **Levels.** `Lo`/`Hi` are the per-channel clip percentiles of the **uncorrected** `D`, masked as in FR-LVL-05. The roll's are pooled without its outlier frames (FR-LVL-01). The steps shift `N` after normalization and stay out of the statistics, so auto levels never undo the operator.
   - **Auto neutral** (FR-LVL-07) then moves red's and blue's `Lo`/`Hi` onto the neutral axis, at green's, so a grey has `N_R = N_G = N_B`:

     ```
     D_R = a_R + b_R·D_G        D_B = a_B + b_B·D_G        (a grey of green density D_G)
     Lo_c = a_c + b_c·Lo_G      Hi_c = a_c + b_c·Hi_G      (c = R, B)
     ```

     The axis is fitted to about 4096 pixels of each frame, each frame weighing the same; frames left out of either end's pool as outliers are left out of it too (FR-LVL-01). A pixel weighs by its chroma, its distance from the axis in red and blue together: Tukey's biweight, from full weight on the axis to none at 0.08 density. The pixels fall in 16 bands of green density between `Lo_G` and `Hi_G`; each band's near-neutral pixels make a point, and the least-squares line through the points, each band counting once, is the next axis. The fit is taken 16 times, each from the last one's axis.
     - **It starts** from the axis the percentiles put greys on. When that finds no clear axis, it starts again from the bands' medians. A frame's own levels start from the roll's axis, and from nowhere else.
     - **It keeps near its start:** each pixel weighs as well by the biweight of its chroma off the axis the fit started from, to none at 0.24. Without it, a roll of sky and snow walked its fit a little further into the sky with every pass.
     - **It is clear** when at least a fifth of the pixels' weight is near the axis, at least 8 of the 16 bands have enough near-neutral pixels to place them, and red's and blue's slopes are between 0.5 and 2. Otherwise each channel keeps its percentiles.
     - **Why a straight line:** on four rolls of four stocks, the fitted ridge keeps within 0.011 to 0.015 `N` of its line from `N` 0.09 up: under 1.5 colour steps on the print. Only below that, where the print is all but black, does the film's toe bend it. A curve fitted per roll followed sky and water instead (§14.1).
     - **Equivariant:** an error in the base moves a channel's densities and its axis alike, so `N` still doesn't depend on the base.
   - **The levels in use** are the frame's own when locked; else its auto levels, from its statistics inside its crop, when the variant takes them from each frame; else the roll's (FR-LVL-02, -03).
   - **The fine-tune** (FR-ADJ-03) moves them per channel: `Lo` by the black offset, `Hi` by the white. `Hi` stays above `Lo` by the least range measured levels keep (`MIN_LEVEL_RANGE`), so the points never meet or cross: a white point moved past it stops there, and a black point moved past it takes the white point with it. Locking takes the levels in use without it, so it never counts twice.
8. **Print curve.** A paper-like characteristic curve. `N` is proportional to the negative's log exposure:

   ```
   N_k   = N_m + 1.05^k · (N − N_m)        K: contrast about mid-grey
   S     = logistic(γ · (N_k − N₀)), rescaled so S = 0 at N = 0 and 1 at N = 1, with no K
   D_p   = Dp_range · (1 − S)              print density
   P     = 10^(−D_p)                       linear positive (reflectance)
   ```

   - The defaults are `γ = 4.5`, `N₀ = 0.1` and `Dp_range = 3.0`, which gives about 10 stops of print range. They are **provisional**. M0 tuned them on a single roll (CineStill 400D, no flat-field), starting from 4 / 0.5 / 2.1, and color was not fitted (`docs/m0-notes.md`). More rolls and a ColorChecker shot on film are still needed.
   - **K** turns the contrast about mid-grey. `N_m` is the `N` at which the curve with no K prints mid-grey (18% reflectance; ≈ 0.46 with the defaults), and K scales `N` about it by 1.05ᵏ before the curve. Mid-grey stays where it is and the slope there scales by 1.05ᵏ, as on a harder or softer paper grade:
     - The curve keeps its shape, and its ends move. K+ blocks the shadows and burns out the highlights sooner. K− gives a flatter print, with lighter blacks and greyer whites.
     - It is still a per-channel function of `N`, so it stays in the lookup table.
9. **Working-space color.** The camera matrix comes from the RAW metadata or the decoder's database. After it comes saturation, from the S step: each channel moves away from the pixel's luminance by the factor `1 + s_S·s`, with `s_S = 0.025` by default, so `s = −40` is greyscale.
   - Neutral balance comes from the levels, which put the roll's greys at equal `N` in every channel (FR-LVL-07), and from the C/M/Y steps, which pick neutral sets (FR-LAB-18).
   - Film dyes aren't colorimetric, so this matrix is an approximation. The operator's C/M/Y steps handle what's left.
10. **Output transform.** Convert with a matrix into the export space, apply its transfer function, and dither when writing 8-bit files. ICC transforms and profile embedding use Little CMS.

**B&W path.** Stages 1–5 run on RGB, then collapse to one channel: luminance by default, or R, G or B (FR-CONV-05). Stages 6–8 apply only `d` and `k`, stage 9 is skipped (S is off on B&W), and exports are written as greyscale (FR-EXP-01). Previews stay RGB.

**Why density.** Every density and colour correction (D, C, M, Y) is an additive offset in the print's exposure. That makes the corrections cheap to apply (a lookup table), predictable (one step always means the same amount on the print, whatever the roll), independent of the image content, and physically the same as a print exposure correction.

## 9. Architecture

### 9.1 Stack

- **Shell:** Tauri 2, using the system webview: WKWebView on macOS, WebView2 on Windows, WebKitGTK on Linux.
- **Core:** Rust in a Cargo workspace. Processing is parallelized with `rayon`.
- **Frontend:** React with TypeScript and Vite.
  - Each frame in the strip is a memoized component keyed by frame ID and render revision.
  - Each tile subscribes only to its own frame's state, not to one object for the whole roll.
  - Together these mean a keypress re-renders only one tile (NFR-PERF-01).

### 9.2 Workspace layout

| Part | What it holds |
|---|---|
| `crates/halid-core` | The pipeline's stages (§8), the data model (§9.6), statistics and LUT baking: pure computation, no I/O, no UI. |
| `crates/halid-raw` | RAW decoding and demosaicing through rawler, whose LGPL-2.1 licence keeps it in this one crate. A fallback decoder is a plan (§9.7). |
| `crates/halid-io` | Files: TIFF and JPEG writers with ICC profiles (lcms2), EXIF and XMP (FR-EXP-07), the scan, variant and library files and their migrations, atomic writes. |
| `crates/halid-state` | The app's rules as a pure state machine (§9.3): commands, events, undo, the library query. No I/O, so it builds to WebAssembly. |
| `crates/halid-engine` | The shell around `halid-state`: runs it on its own thread, carries out its effects (the files, autosave, folder listing and import, previews, exports), and reports what it found as facts. |
| `crates/halid-wasm` | `halid-state` compiled to WebAssembly, for the UI's mock backend. |
| `crates/halid-cli` | Developer tooling, not shipped to users: the golden-image regression harness and the frame detection checks (§12), the synthetic rolls and libraries the tests are made from, and the export benchmark. |
| `app/` | The Tauri shell: commands in, event batches out, previews over `fc://`. |
| `ui/` | The React UI: the library, the scanning strip, the detail view, the key maps. |

### 9.3 State and IPC

- **The Rust side holds the source of truth.** `halid-state` holds the library, the loaded scans, the open scan and the undo histories, and every rule that changes them.
  - It is pure. It takes one input at a time: a command from the UI, or a fact from the shell, such as a scan's files having been read, a folder listed, a variant analysed or a frame rendered.
  - For each input it returns a reply, a batch of events and the side effects to carry out.
  - `halid-engine`, the shell, does the I/O. The UI renders from the events.
  - Every request from the UI is the core's command. One that needs file I/O or a frame's pixels asks the shell for it as a side effect, and replies once the shell has answered with a fact: `relink_scan`, `scan_folder`, `import_scan`, `start_over`, `bring_back`, `check_flat`, `export_key_map`, `read_key_map`, `earlier_settings`, `pick_neutral`, `sample_base`, and `scan_camera`, the open scan's camera for Copy diagnostics. The shell has no commands of its own: it does the I/O and turns what it found into facts, and the core decides.
  - A command that needs something first is held until the shell has answered: the core has it look for the folder the command reads or writes at once (`check_scans`, below), then read the scans it needs, check an export's destination, or save what was still to save before a scan leaves the library. It runs the command then, and its reply is the reply to the last answer.
  - The browser build runs the same `halid-state`, compiled to WebAssembly, on mock data.
- **One ordered stream.**
  - Every input produces one batch of events with a sequence number, and the UI applies each batch as one change.
  - A command's reply carries its batch's sequence number, and the UI's `await` resolves once that batch is applied.
  - The UI sends commands one at a time, in the order the keys were pressed.
  - `snapshot` resends the whole state, at start-up or after a missed batch.
  - The types are generated from Rust into `ui/src/backend/contract.gen.ts`. Below, names are written in snake case; on the wire they are camelCase (`apply_action` is `applyAction`).
- **Library commands:**
  - `get_catalog()`: the formats, the stock catalog, the RAW extensions, every control (the settings registry, below), and the file name template's tokens, each with its kind: text, or a number, which takes a width (FR-EXP-04).
  - `set_preferences(preferences)`: all of the user's preferences at once (FR-DATA-06): the step sizes (FR-LAB-04), the step convention (Shift's multiplier and the sign toggles, FR-LAB-05), the key preset (FR-KEY-02), preview rendering (FR-VIEW-05), what before/after shows (FR-VIEW-01), and the export settings (§6.9). Each is kept within its control's range.
  - `set_preference(control, op)`: one preference, set, nudged a step or reset through its control, as the Preferences sheet and the Export tab change them (the settings registry, below).
  - `set_key_map(overrides)`: the user's key map changes, all of them at once (FR-KEY-06). Each names a preset, the action (its scope, command and arguments) and its keys; the core keeps them as they are, and the UI's key map decides what they mean.
  - `export_key_map(path)` and `read_key_map(path)`: the core has the shell write the key map changes to a file the user chose, or read them from one; the UI then sends what it can take with `set_key_map`.
  - `set_library_query(query)`: filters, sort and search (FR-LIB-09, -10). The result arrives as a `library_view` event, and again whenever the library changes. This takes the place of `list_rolls(sort, filter)` and `get_roll(roll_id)`: the UI holds every roll's entry from the `library` event.
  - `suggest_roll_name(stock, shot)`: the default name and same-day order, and whether it's only the stand-in, “Roll”, with no stock or shot date to name it by (FR-LIB-06)
  - `suggest_names(field, typed, roll?)`: what a roll's camera or lens field offers for what's typed (FR-LIB-06), from the library's rolls but the one being edited. Names that differ only in case, accents or spaces at the ends are one, as for the Camera filter.
  - `update_roll_meta(roll_id, patch)`
  - `add_custom_stock(name, process, iso)`: saves a custom stock for reuse and returns it, with the ID the core gives it from its name (FR-LIB-03)
  - `close_folder()`: a new import lets the last one's folder go (FR-IMP-01): a read under way stops, and none is listed. Leaving the import doesn't: a folder still being read is there when you come back. The new import's scan setup starts from the last used setup's (below).
  - `change_import(patch)`: the import's scan setup as its setup step changes it (FR-IMP-06): the setup by name, where the flat-field comes from (the one suggested, a file picked, or none), the file picked, and the film's side. The core holds them, and the `import` event says what follows. The flat-field suggested is the folder's own, when one of its files looks like one, or else the setup's; the files the import makes frames of are the folder's but the flat-field it uses; the film's side is the one chosen, or the setup's; and the library's setup of that name as the scan will have it, with the flat-field and side chosen, is what the step sums up (none for a new setup's name); and what a new setup is called when no name is typed. Another of the library's setups chosen brings its side with it; a new setup's name, as it's typed, leaves the side as chosen. A folder listed suggests its own flat-field again, and the file picked goes.
  - `check_import_flat()`: the import's flat-field checked against its folder, as its setup step shows it (FR-LENS-03), with `check_flat`'s findings: the core has the shell check it once for each flat-field and folder, with a revision, and drops an answer to an earlier ask. The shell keeps the flat-field's picture from the same read for the setup step (`flat`, §9.4).
  - `scan_folder(path)`: the core has the shell list a folder to import (FR-IMP-02): its RAW files, the settings it has and the folders beside it (below). The core refuses one without RAW files at once. It then has each file read in the background (`read_folder`, below): its metadata and embedded thumbnail, not its image data, and how even it is. Until then `folder_reading` says how many have been read. Another folder chosen meanwhile supersedes the read, and the core drops what it reports. The core sums the folder up from what was read, as it does in the browser build, and sends it as `folder_listed`:
    - Each file's embedded thumbnail, at most 256 px, kept as a JPEG for the folder step to show (`listed`, §9.4; FR-IMP-01). Only the folder listed last keeps them. A file without one shows none: no thumbnail is made from the RAW data, which would need converting first.
    - Its RAW files in frame order: by file name, unless the camera's file counter wrapped during the roll (`DSC_9999`, then `DSC_0001`). Then the capture times give the name order turned round to start at a later name, and they win (FR-IMP-01).
    - The camera most of the files name, and the first and last capture time (EXIF `DateTimeOriginal`). The first's day is the scan date the listing suggests (FR-LIB-05).
    - The folders beside it, its own among them, to step through (FR-IMP-01): its parent's folders that hold RAW files, by name, hidden ones left out. The shell counts each one's RAW files from its entries alone, opening none: 7 ms for 300 folders of 36 files.
    - A file that looks like a flat-field: the most even one, if it is even enough. Its luminance, averaged over a grid across the central 80%, is fitted with a smooth (quadratic) falloff; it qualifies when what's left is under 3% of its mean. A frame of film, with its picture, rebate and holder edges, leaves far more. Files without an embedded thumbnail are decoded at proxy size for this.
    - How far apart the frames' exposures are, when they differ (FR-IMP-10): the least and most of each setting, the flat-field left out. Each file's exposure time, f-number and ISO speed are read from its EXIF with its camera and capture time, so the read takes no longer.
    - The settings the folder already has (FR-LIB-12), read without changing anything: a damaged file is read from its `.bak` but not put back, and an M0 folder isn't migrated. The shell says what it read: a scan's settings, with its roll, its frames, its scan date and when they were last saved (the newest of their files), or why they can't be read. The core reads that against the library, and the listing says which the folder's are, and so what the import asks (FR-IMP-09): a scan the library doesn't have (*keep* or *start over*), one it has (neither: the one to work on), damaged with no usable `.bak` (only *start over*), or saved by a newer version or unreadable (nothing).
  - `check_flat(flat, folder?)`: the core has the shell check a flat-field (FR-LENS-03): its exposure, and against the folder's first frame when there is one: camera, size and orientation. It replies with what is wrong, the brightest channel's peak, and the frames' camera.
  - `import_scan(path, target, setup, recipe, scan_date, settings)`: a new roll, or a new scan of an existing roll. The core has the shell list the folder's RAW files and read the state it carries, and the core puts them in frame order (FR-IMP-01), as `scan_folder` showed them. `setup` is a name, a flat-field (or none) and whether the film faced the camera emulsion side (or not said): the core uses the setup of that name, or saves a new one. Without a name, a flat-field or the emulsion side still makes one, named after the camera the folder's files name ("Nikon Z 6II setup"), or "Scan setup"; with neither, there's no setup. A flat the import brings becomes that setup's flat from then on (the newest of the rig it stands for); scans made before keep theirs. The side it says becomes the setup's too, as an edit of it: scans made before ask about it when they're next opened (FR-LENS-02). Not said, the side is the setup's, and a new setup isn't mirrored. The scan's copy has the import's flat, or none, and the side. The setups are kept with the last used first, and the next import starts from it (FR-IMP-06). `settings` is what to do with the settings the folder already has, as the person answered (FR-IMP-09). With *keep*, the scan and its roll come back as they were, and the target, setup, recipe and scan date don't apply; a folder without settings is imported as new. With *start over*, what the folder holds is first set aside as `start_over(scan_id)` does, nothing deleted: as `.halid.previous`, or `.halid.damaged` when it's damaged, the name the core gives it (the listing says it too). The shell reads the folder's settings without changing anything, and the core says first whether they may be set aside: not a scan the library has, nor state saved by a newer version or that can't be read, and only when the import would go ahead without it (frames left once the flat-field is out, the roll it joins, its recipe), so an import refused moves nothing. It then has the shell set them aside (a side effect, below), and imports the folder as new once the shell says they are; the import's reply waits for that. Without an answer, a folder that has settings is refused (`settings_found`): it had none when it was listed, and the UI asks. A folder whose saved state can't be read is refused whatever the answer, and nothing is written to it (NFR-REL-02): state saved by a newer version of the app, or a damaged file with no usable `.bak`.
  - The scan-setup library (FR-LENS-02): `create_setup(name)`, `update_setup(setup, patch)` (name, lens, magnification, k1, mirrored), `set_setup_flat(setup, flat?)`, checked first with `check_flat`, and `delete_setup(setup)`. Names are unique; a new setup's is numbered ("New setup 2") and it comes last, never used. None of these changes a scan: each keeps its copy.
  - The recipe library (FR-ADJ-06): `create_recipe(name, from)`, `update_recipe(recipe, patch)` (name, or the steps of a frame `from`) and `delete_recipe(recipe)`, by name; the steps are an open frame's, as the core reads them. Names are unique; a new recipe's is numbered ("New recipe 2") and it comes last. Renaming or deleting one carries over to the stocks it was last used with. None of these changes a variant: each keeps its copy.
  - `set_variant_recipe(scan, variant, recipe?)`: copies the recipe into the variant, or takes it away. It's a change to the variant's own settings, undone as they are, and every frame renders again keeping its state. A frame whose own steps are the recipe's has them cleared as part of the same change, so it gets them once. It becomes the recipe last used with the roll's stock; `import_scan`'s `recipe` does the same for a new scan's first variant.
  - The export presets (FR-EXP-08), by name: `create_export_preset(name)` from the settings in use, numbered like a setup's, and the chosen one now; `rename_export_preset(preset, name)`; `save_export_preset(preset)`, the settings in use into it; `delete_export_preset(preset)`; and `choose_export_preset(preset?)`, which sets every export setting to the preset's, or chooses none and leaves them. The preferences name the chosen one, and the UI is told whether the settings have changed since.
  - `set_scan_setup(scan, setup, apply)`: "Change setup…" copies the setup into the scan, which becomes the setup's last use, and analyses and renders every variant of the scan again with its flat-field, k1 and mirror. When the mirror changes, the frames flipped by hand keep how they look: their flips and histories are put in the new mirror's terms. The reply says how the setup renders the scan differently from its copy; without `apply`, nothing changes, which is how the UI finds that a scan's own setup chosen again would change nothing.
  - `keep_scan_setup(scan)`: the scan keeps its copy over its setup as edited since; its copy takes the setup's count of edits, so it isn't asked again until the next one.
  - `relink_flat(scan, flat)`: "Locate…" points the scan's copy to where its missing flat-field file is now, and the scan renders with it again. The flat-field is left out of the frames when it is in the folder. A folder that already carries its state (`scan.json`, or M0's `roll.json`, migrated) keeps it: the scan keeps its ID, frames and variants, and joins its own roll, which comes back if the library doesn't have it (FR-LIB-12).
  - `check_scans()`: the core has the shell look for every scan's folder at start-up and again when the window gets focus (FR-LIB-11), and check every flat-field in use again; and, as a command waits for it (above), for the folder a command reads or writes at once, such as opening a scan, an export or start over. A command that changes only what the core holds, such as a step, waits for no look, as on a share each look is a round trip: the open scan's folder is looked for after it, off the thread, one look at a time, and once more when commands came meanwhile. A folder found gone then puts the scan offline and refuses its next edit; an edit made before that is kept, and saved once the folder is back. It looks for them side by side, as on a network share each look is a round trip. At start-up and at focus it looks off the thread every command waits for, as on a share that's mounted but doesn't answer a look waits for its timeout: `check_scans` replies at once, and the core asks for one look at a time, and for one more after it when the window got focus again meanwhile, as a drive may have come or gone since. It reports which folders are there, with the RAW files in those of the scans the core has read, and the scan whose saved state each of those holds (`folders_checked`), and the core decides: an answer about a folder its scan has left meanwhile, relinked or removed from the library, is dropped; a folder gone puts its scan offline, and one back brings it online, read first (a side effect) if the core hasn't loaded it. A folder that holds another scan's state isn't this scan's folder any more, whether it's read or looked for (another drive of the same name, folders swapped), and nor is one with no state, unless the core has read the scan and the folder holds its RAW files (§9.6), as a folder put where the scan's was may hold another roll never imported: the scan goes offline, or stays so, and takes none of it, and "Locate…" says whose it is. The same rule decides, read, looked for or relinked. A scan that goes offline while it's open stays open, its edits refused. A save never makes a scan's folder again, never writes or deletes a scan's state in a folder whose state names another scan, and never writes it into one with no state that doesn't hold the scan's RAW files, as folders can change hands between two looks: one that finds the folder gone, or not the scan's, puts the scan offline, and what it had to save is saved once the scan is back. A scan whose files the core has loaded keeps them, as they're newer than the folder's: they're written back, with roll metadata edited meanwhile (the library's copy wins, §9.6). A folder that's there but whose saved state can't be read isn't offline: its scan says why it can't open, keeps its library entry, and is never written to (NFR-REL-02). A loaded scan's frames are matched to its RAW files again, so a file renamed or deleted outside the app while the scan is read is found (FR-DATA-07).
  - `relink_scan(scan_id, path)`: "Locate…" (FR-LIB-11). The core has the shell read the chosen folder (its RAW files and saved state), and the folders the other offline scans would be at if they moved with it: those whose last path starts where this scan's did, the same place under the new one (a drive renamed, a parent folder moved). The core decides:
    - **this scan's saved state:** relinked;
    - **this scan's RAW files without saved state** (§9.6): relinked, and the scan's state written there, if the core has it loaded; otherwise refused, as its corrections would be lost;
    - **another scan's state, or other RAW files:** refused, with the scan expected and what was found (`not_this_scan`);
    - **saved state that can't be read:** refused, as at import (NFR-REL-02).
    
    The other offline scans found where they moved, with their own saved state, are relinked too, and the reply names them. A flat-field file inside a relinked folder moved with it: every setup that points into the old folder (the scans' copies, and the library's setups) points into the new one.
  - `start_over(scan_id)`: "Start over…" for a library scan whose saved state is damaged with no usable `.bak` (NFR-REL-02). The core says first whether it can: not for state saved by a newer version (updating the app opens it), one that can't be read (its permissions), an offline scan, or a folder with no frames. The core then has the shell move every place the scan's state is kept aside (a side effect, below), nothing deleted, and makes the scan anew once it has: `.halid` (or `.filmconv`) becomes `.halid.damaged` beside the RAWs, numbered if one is there, and the data directory's fallback the same. If one can't be moved, those moved go back and the command is refused. The core makes the scan anew from the folder's RAW files, in frame order as at import: the same scan ID in the same roll, the scan date and setup the library's summary keeps, and one variant, `default`, every frame from auto, with the recipe last used with the roll's stock. The roll's pick moves to it.
  - `earlier_settings(scan_id)`: the scan's earlier settings (FR-DATA-08), set aside by start over beside its own, in every place they're kept: each by its name (`previous`, `previous-2`, `damaged`…) and what it is, read whole without changing anything (its scan and every variant), the newest saved first.
  - `bring_back(scan_id, name)`: the earlier settings of that name come back (FR-DATA-08). The core has the shell read them whole, without changing anything, and says first whether they may: the scan online, settings that can be read, and not another library scan's. What the scan has still to save is saved, then the shell moves its settings aside as `previous` (numbered), and the earlier ones into their place, in every place they're kept; if one can't be moved, every move goes back. It reads the folder again, and the core puts the scan it holds in the library in place of the one that was, as an import that keeps a folder's settings does: in its own roll, which comes back if the library doesn't have it. A roll left with no scans goes. If the core can't take it, the two change places again. The reply names the scan, its roll, and where the scan's own settings went.
  - `create_variant(scan_id, from)`: `from` is a variant to duplicate, or `auto`. Unnamed, a duplicate is named after its source ("warm copy", then "warm copy 2"), and one from auto by its place ("variant 3").
  - `rename_variant`, `delete_variant(scan_id, variant_id, apply)`, and `library_undo` / `library_redo` for a deleted variant (the roll page's `Ctrl+Z`). A deleted pick hands the pick to the variant before it, or the one after. An offline scan's variants aren't deleted, by a redo either (FR-LIB-11): the file would stay on the drive, and come back. A variant whose file can't be deleted (a read-only folder, a folder gone meanwhile) is put back where it was, no longer a delete to undo, and the user is told why.
  - `set_roll_variant(variant)` and `variant_control(scan_id, variant_id, control, op)`: the roll page says which variant it shows, and its Conversion section changes that variant's own settings, open or not, through the settings registry below. The core sends the variant's settings (`roll_variant` event) at once and again whenever anything changes them, a new stock's film type included, so the page keeps no copy. A change is one step to undo, as Edit's are. An offline scan's are out of reach. `get_variant(scan_id, variant_id)` reads any variant's.
  - `update_roll_meta(roll_id, patch)`: the reply says whether the format's aspect changed and how many variants a new stock moved to its film type, reading the roll's scans first to count them.
  - `set_pick(roll_id, scan_id, variant_id)`
  - `remove_from_library(roll_id | scan_id, apply)`, which never deletes files. A removed scan that held the pick hands it to the first variant of the roll's first scan left; the UI removes a roll's only scan by removing the roll. This and `delete_variant` reply with where the pick moves, if it does; without `apply`, nothing changes, and the confirmation says it.
- **The settings registry:** every setting besides the Lab steps is declared once, in `halid-state`, with its scope, its paste group, and its range (minimum, maximum, step, coarse step, default, unit), its choices and default, or, for text, its default and maximum length. The catalog carries the declarations, and the UI builds Edit's sidebar, the roll page's Conversion section and Preferences from them; their labels, units' words and places are one table in the UI.
  - **The variant's** (every frame shares them): the process (the film type), the B&W source (B&W only), the base mode, auto levels from the whole roll or each frame, and the clip points.
  - **The frame's:** its levels, auto or locked at those its last render used; the fine-tune's black and white points per channel and whether they're linked (always on B&W); perspective, straighten, rotate and flip.
  - **The user's:** the preferences above, and the export settings: the format, TIFF compression, JPEG quality, colour space, size and long edge, destination and folder, the file name template, and what to do with a file that exists (FR-EXP-01…06, -10). One that doesn't apply, such as the compression of a JPEG, is inactive. The template keeps what is typed; its errors are reported where it's used.
  - **Paste groups:** the Lab steps; the levels (with the fine-tune); and straighten, rotate and flip. The crop and the corners are never pasted.
- **Scan commands:**
  - `open_scan(scan_id, variant_id)` and `close_scan()`. Opening renders the scan's frames and analyses it again, from the engine's cache: where detection found each frame, which corners placed by hand can go back to (FR-GEO-01). Its reply says whether the scan's setup was edited since the scan took it or kept its own, and how it would render differently (FR-LENS-02); the UI asks when the user comes to the scan.
  - `apply_action(frame_id, action, moves_to?)`, where `moves_to` is the frame the cursor moves on to with it, as Edit's accept and skip do: an undo there takes it back while nothing has changed since (FR-LAB-11). An action is:
    - a Lab step, accept, skip, copy previous, reset or apply to remaining (§5.3);
    - `reset_colour`: C, M and Y back to 0, refused on B&W (FR-LAB-13);
    - `control(control, op)`: a setting set, nudged a step (or to the next choice), or reset to its default. A variant's setting changes the variant: every frame renders again and keeps its state, and the roll is analysed again. A frame's opens it again if it was accepted. A Lab step and a control's change say which run they belong to (`run`, numbered by the UI): a key held or pressed again quickly, or a drag. A run's later steps amend the change it made while that is still the last change to those frames, so a whole run is one step to undo; after another change, or when the run's first step changed nothing, its step is a change of its own;
    - `reset_corrections`: `Ctrl+⌫`, every correction off but the geometry (the Lab steps, the levels back to auto, the fine-tune gone);
    - `set_crop(crop)` in the frame view, kept at the format's aspect inside the picture; `reset_crop`; and `place_corners(corners)` in the capture view, which makes the frame's largest crop the crop again, and with the preference on makes the frame teach its run (FR-GEO-11);
    - `teach_roll`: the frame's corners, placed by hand, teach its run of the roll, or stop (FR-GEO-11). The frame that taught before stops in the same change; which frame teaches is a flag in its geometry, and no setting of the frame's: an accepted frame stays accepted.
  - `decide(frame_ids, decision, moves_to?)`: several frames accepted, or their accept or skip toggled, as one change: the frames on show for accept strip (FR-LAB-14), or the selection (FR-ROLL-03). `moves_to` is as for `apply_action`, as accept strip moves on.
  - `undo(frame_id, only?)` / `redo(frame_id, only?)`: the newest change that touched the frame, its own or its variant's; redo, the one undone last (FR-LAB-11). On the frame the newest change moved the cursor on to, that change, from the frame it was made on. A change to several frames is undone on all of them. With `only` a `run`, only the change that run made, and nothing when another change is the newest: how one of Edit's modes undoes its own straightening (§10.2). With `only` a decision, only a change of frames' states alone (an accept, a skip, or one taken back): Review's undo (FR-LAB-20). The reply names the frame it stepped from, where the cursor goes, the frames it changed, and the change: a decision, the Lab steps alone by the same amount on each frame (as the user reads them, FR-LAB-05), another change to frames, or the variant's settings.
  - `set_active_frame(frame_id)`: the UI owns the cursor and writes it through, so reopening restores it (FR-DATA-04)
  - `detect_again(frame_ids)`: "Detect frame again" puts frames back on the corners detection found, in place of corners placed by hand; one change, undone like any other (FR-GEO-01)
  - `flip_scan(frame_id)`: "Flip the whole scan" (FR-GEO-03). The scan's copy of its setup is mirrored the other way, and the library's setup it was made with too. Every frame's flip, in every variant and in their undo histories, is first put in terms of the new mirror, which changes no frame's look; then each variant's frames not flipped by hand flip, as one change made from the frame, so an undo there takes it back. Every frame renders again.
  - `turn_scan(frame_id)`: "Turn the whole scan 180°" (FR-GEO-12). The scan turns upside down, or back. Every frame's quarter turns, in every variant and in their undo histories, are first put in terms of the new turn, which changes no frame's look; then each variant's frames turn a half turn, as one change made from the frame, so an undo there takes it back. Every frame renders again.
  - `fit_crop(frame_id, crop?, hold, drawn_in?)`: crop mode's draft as the frame would keep it, in the frame view: at the format's aspect inside the picture, or with no crop the largest (what resetting gives). `hold` says what the hand did. A moved box keeps its size and stops at the picture's edge, sliding along it. A dragged edge holds the opposite side on its line: the box grows from it as far as it can, sliding along it. A dragged corner holds the opposite corner. A box that can't fit at its size, and a crop set from outside, shrink about their centre. Whenever the frame's geometry changes under an open box, whatever changed it (a straighten, a turn, new corners, an undo), the box is fitted again about its centre. `drawn_in` is the view's turn and flip when the box was drawn: the reply, which says the view's turn now, carries it through a turn. The UI shows only fitted boxes, one fit at a time, and `Enter` waits for the last. It changes nothing, so a crop drawn and moved in crop mode is one change when it is committed. A frame's layout also gives the corners detection found, which the corners mode goes back to, and the view's turn and flip, its scan's mirror included, which crop mode opens in.
  - `fit_corners(frame_id, corners, hold, how)`: the corners mode's draft fitted to the edges detection found on the frame's capture (FR-GEO-09), in the capture view. `hold` is the corner or the side the hand moved. `how` is `free` (where the hand put them, inside the capture), `snap` (let go: a held side, or a held corner's sides, whose ends both lie within `tolerance` of an edge found on that side, as a share of the capture's width, go onto the nearest; the corners at a side's ends slide along the sides beside it) or `next` (the held side onto the next edge found beyond it, outwards or inwards). It changes nothing: the draft is placed with `place_corners`.
  - `copy_settings(frame_id)` keeps a frame's settings for the session (FR-ROLL-01); `paste(frame_ids, groups)` pastes the groups chosen, or the last ones (every group at first), as one change (FR-ROLL-02).
  - `pick_neutral(frame_id, region)` and `sample_base(frame_id, region)`: the core has the shell sample the region (in the final view, or on the capture), with what renders the frame; the reply is the core's to the sample:
    - pick neutral (FR-LAB-18) sets whole C, M and Y steps that make the region neutral and keep its density, as one change; it is refused on B&W, and until the roll's analysis has found its base and levels, which the sample is read through;
    - the base eyedropper (FR-CONV-03) is refused unless the region lies on the rebate; then the base is manual, sampled from that frame, for every frame.
  - `gpu_fixtures()` and `report_gpu(report)`: GPU previews' self-test patches, and what the UI found (no WebGL2, the self-test's read-back pixels, a lost context); the core judges a self-test and decides where previews render (FR-VIEW-05, §9.4)
- **Export commands** (§6.9, §9.5):
  - `plan_export(scan, variant, scope)`: what exporting the whole roll, or one frame, would do. It changes nothing. The export dialog shows it:
    - the frames by state, and the offers (export N accepted, export N not skipped, export all N, export frame N) with the one that comes first (FR-LAB-12), each with how many of its files are in the destination already (FR-EXP-04);
    - the settings, the destination and the first file names, the first as `name_preview` gives it (the file name field in the dialog's settings);
    - or what stops it: the scan offline, not analysed yet, the template's error, no folder chosen, or a folder that can't be written to.

    A scan that isn't loaded is read first, as for `get_variant`. Then the core has the shell check whether the destination can be written to, and which of the offers' file names are there already, before it plans, as it has the scans a command needs read; the shell creates nothing.
  - `export(scan, variant, offer)`: plans again, then queues a job with everything taken now: each frame's render (as a render effect carries it) and file name, the destination, the output settings and what to do with a file that exists. A later change never alters the job.
  - `name_preview(frame)`: each token's value for a frame, the name the template gives it, or its error, and the folder it goes to: the Export tab's token list, result and destination. It replies at once. Whether that folder can be written to comes after, in `destination`: the core has the shell check a folder it hasn't checked yet, off the engine's thread, so no key on the tab waits for a test write on a share.
  - `cancel_job(job)`: a waiting job is dropped; the running one stops after the frame being written, and the frames already written stay. `cancel_all()` before quitting, and `clear_jobs()` for the finished ones.
  - `retry_job(job)`: a finished job that started, and left frames not written (failed or cancelled), gives them to a new job with its names, renders and settings. Each job says how many a retry would export, once.
- **Events:**
  - `library`: every roll, the offline scans, the custom stocks, the scan setups and the flat-field files as checked
  - `setups`: the scan setups, the last used first, each with how many of the library's scans were made with it, its newest scan date, and that scan's folder (what a new flat is checked against)
  - `flats`: flat-field files checked again: OK, warned (clipped or underexposed), or missing
  - `library_updated`: rolls changed or removed
  - `library_view`: the library query's result: the rolls in order; sorted by a date, the months they fall under (FR-LIB-14); those whose name says their stock already, whose rows leave it out, and those whose rows name their camera (FR-LIB-01); and, of the whole library, each roll's place among the rolls shot the same day (FR-LIB-08) and the rolls with a scan offline (FR-LIB-11)
  - `scan_offline { scan_id }` / `scan_online { scan_id }`
  - `scan_opened`: the whole open scan; `scan_closed`
  - `frame_updated`: the changed frames, each whole, with its revision, its steps as the user reads them (FR-LAB-05), and, once a render has told the core its capture's size, where its overlays sit in the views of §9.4 (the crop box, the frame's corners, the picture's outline, and where the base eyedropper starts, just above the frame's top edge), in normalised coordinates: the UI does no geometry maths; and why it shows no picture, if it doesn't: its RAW file can't be read, or its render failed (NFR-REL-03)
  - `preferences`: the user's preferences, at start-up and when they change
  - `preview_mode`: where previews render (the GPU or the CPU), whether that fell back, and what the GPU's self-test found: at start-up and when it changes
  - `variant_updated`: the open variant's own settings
  - `clipboard`: what "Copy" kept (the frame, its settings, and its steps as the user reads them) and the groups a plain paste takes: when a frame is copied, and when a paste chooses other groups (FR-ROLL-01, -02)
  - `folder_reading { path, files, read }`: the folder being read to import, with how many RAW files it holds and how many have been read; none once it's summed up, superseded or let go (FR-IMP-01)
  - `folder_listed { listing }`: the folder to import, summed up (`scan_folder`), with the scan date it suggests and the answers its settings take, the main one first; none once a new import lets it go
  - `import { import }`: the import being set up (`change_import`): its scan setup as chosen, the setup's name, the flat-field suggested and the one it uses, the film's side, the files it makes frames of, and its flat-field's check once it's in
  - `import_progress { scan_id, total, read, detected, rendered, failed, check, done }`: an import's progress by stage (FR-IMP-04): of its frames, how many were read (their proxies made or found in the cache), found on their captures (`check` lists those detection was unsure of, FR-GEO-01) and rendered. The files that couldn't be read (`failed`) count in every stage. The import is done once every frame is read: the roll opens, and its frames are found and rendered as they're used (FR-IMP-04). It's reported until every frame is through every stage, in whatever order they come: a scan brought back with its settings can render before its files are read.
  - `frame_rendered`: a frame's render statistics and the exposure verdict on them; a frame's latest comes with it in `frame_updated` too
  - `roll_stats_updated`
  - `exports`: every export job, with its title, destination and settings, its state (running, waiting, done, done with failures, cancelled), the frame being written, and its counts: written, kept both, skipped, replaced, and failed, with the reasons (FR-EXP-05)
  - `save_failed { doc, problem }`: a document couldn't be saved (its file, a newer version's file there, or its folder gone); the change stays in memory, and the shell tries again when everything is saved
  - `restored { files }`: files that were damaged came back from their `.bak` (NFR-REL-02); the UI says so, and that the latest change may be missing
  - `suggested { suggestion }`: something to offer, once, as it becomes likely: a user's change that leaves two frames of the open variant flipped by hand, where there were fewer, offers to flip the whole scan (FR-GEO-03). The UI says so, with the key.
  - `taught { frame, frames }`: a frame of the open variant began teaching its run, or its corners were placed again while it does, and the analysis that followed placed `frames` of the frames to check again by it (FR-GEO-11). The UI says so.
  - `scan_kept_at { scan_id, at }`: where a scan's state is kept when its folder can't take it (FR-DATA-02), or none once it's in the folder again; the header says READ-ONLY FOLDER
  - `destination { folder, writable }`: whether an export destination can be written to, when the shell first checks it and whenever a check finds it changed (FR-EXP-10); the Export tab and the export dialog say *read-only drive* by its path
- **Side effects:** each carries what the shell needs to carry it out, so the shell keeps no copy of the state.
  - Save a document. The shell debounces (FR-DATA-03), and takes the document's content from the core when it writes it, so a change costs the same however large the library is (NFR-PERF-08). It writes on a thread of its own, in order, so no command waits for a save: on a network share a save is several round trips, and a key pressed during one would show its step only once it ended. What reads, moves or deletes a scan's saved state waits for the saves under way first. It says where it saved a scan's state each time it does (FR-DATA-02), or why it couldn't.
  - Save everything still to save, now: when a scan closes (FR-DATA-03), and before a scan leaves the library and the core forgets it, which waits for it. It waits for the saves under way too, and tries again those that failed.
  - Delete a variant's file.
  - Read a scan's folder: a scan a command needs, or one whose folder is back, which the core hasn't loaded. The shell reports what it read, where the scan's state is kept (FR-DATA-02), and the files that came back from their `.bak`.
  - Look for scans' folders (FR-LIB-11): every scan's at start, before a command the one it reads or writes at once, and after any other the one open. The shell reports those gone, and the core puts their scans offline.
  - Check whether an export's destination can be written to (FR-EXP-10), and which of the names asked about are there already, creating nothing: before an export or its plan, which wait for it, and for the Export tab's preview, which doesn't, off the engine's thread.
  - At start, keep the thumbnails of the library's scans only (§9.4).
  - Read a folder to import (`read_folder`): each of its RAW files at a glance, at a revision, on a thread of the shell's own, so the engine goes on answering meanwhile. The shell reports how many it has read as it goes, then what it read; its thumbnails are served before the UI hears of the listing, once the core says the read is the one it wants. A newer read, or `close_folder`, supersedes it: the shell stops after the files it has started, and the core drops what it reports.
  - Analyse a variant: its folder and flat-field, its look, and each frame's file, geometry (whose corners, placed by hand, may teach the frame's run, FR-GEO-11) and whether it is skipped. The shell reports each frame as it reads it; then, once the roll's setup is solved and each frame placed in it, the frame it found on each capture (FR-GEO-01), once for each frame; then the film base, each frame's scan exposure and the roll levels (FR-CONV-02), with the roll's own neutral axis when it's clear; the core renders every frame again if they changed. A variant whose own axis may be unclear is analysed with its stock's (FR-LVL-07): its kept copy, or the library's, which the core works out from its rolls' summaries; the shell says when the roll levels took it, and the core keeps it. A roll given another stock is analysed again. Every import is analysed, a folder that carries its state too, so its frames are read and counted. Each analysis has a revision, as a frame's render does: a change made while one runs asks for another, which supersedes it (the shell may stop it), and the core drops what the older one reports, whichever finishes first (its base, levels, blank frames and detections are of settings the variant no longer has; the newer one reports them all again).
    - **Frame detection** fits one frame to the whole roll before it places any one: one camera's gate exposed every frame and one setup photographed them, so on every capture the frame is the same quad (its width, its height and how each side slopes), and only the film's place under the camera differs: a shift across and down and a small turn. It runs in stages (`crates/halid-core/src/detect/`), each frame's detail proxy observed once (the observation is cached with it), then the roll's gate from every observation, then each frame placed in it (cached with the setup it was placed in).
    - **Observe:** the capture is read in strips across each of its four sides, at about a pixel to the unit whatever the proxy's size (`UNITS` in `observe.rs`, the capture's short side). Along each strip, a step is a place where the density steps up going into the picture from a thin band of film that is even and near the capture's base: the rebate, or the gap to the next frame. Each step has a weight, and its place is found between pixels, where the density climbs fastest. The holder (far denser than film) and light (clipped, or well below the base) are no such band, so their edges weigh nothing. The capture's base is the thinnest density common on its film, or the film's thinnest half percent; film beside light is part light, thinner than any film, and is left out of both (`classes.rs`), or a capture with light along its film would take them for its base and read every gap as too dense to lie outside a frame; a line in the picture has picture outside it, uneven, and weighs little. The capture also says where its holder ends on each side, and whether its holder is plainly one (`HOLDER_OPAQUE` in `classes.rs`). Nothing is decided about the frame.
    - **The roll's gate** (`gate.rs`): the quad that, moved onto each capture as that capture's steps ask, lies on the most steps of the whole roll. Gates to try come from the captures that show all four sides, each side the heaviest line of steps in its half of the capture, parallel enough and of the format's aspect either way round; and one from the roll's medians, its width from the captures that show a left and a right, its height from those that show a top and a bottom. The one that weighs the most over a spread of the roll's captures, each under its own best motion, is kept, and then fitted: the gate from the medians of what doesn't move with the film (the captures' own widths, heights and slopes, where both sides are strong), and each capture's motion to the gate, in turn. A hidden or faint side doesn't drag the gate, and a line in a picture can't take a side's place: the gate doesn't bend to one capture. **A bent side:** a camera's gate bent at a corner exposes frames whose end runs straight most of the way and then out (a compact camera's, by 40 to 60 sensor pixels over the last third). Such a side has no one direction: one whose two halves turn apart by more than `BENT` on half the captures that show both takes the direction of the side across, as a hidden side does, on the gate and on each capture, and its place from the capture's own line. A straight side keeps its own slope, so a roll photographed at a slant keeps the slant its sides show. **A dimension the roll can't measure** (no three captures, or not all of a shorter roll, show both its sides strongly) is the format's aspect of the other, and none of the roll's frames is sure. **Unless the holder bounds it:** a side no capture shows, across from one the roll does show, is hidden by the holder on the whole roll when the captures show more of the frame, up to the holder, than the format's aspect makes the gate, and the frame up to the holder is still near the format's aspect: the frame runs on under the holder there. With neither dimension, there is no gate. **Two goes:** a roll photographed in two goes, the camera moved in between, has a run of captures a little bigger or smaller. When enough captures' own widths or heights are off the gate's, a second gate is fitted to them, and the one point along the roll is found where changing gate gains the most; each run then has its own gate, when the gain is worth it. The roll's holder is plainly one when it is on at least half the captures (a thin picture's glare lifts a holder's density on a capture or two).
    - **Place:** a frame is the gate where its capture's steps put it: the turn and the shift, sought near the holder's window and then settled finely, at which the gate's four sides weigh the most. A side the capture shows (its own line there, within a few units of the gate's, on a share of its strips: `OWN` and `SHOWS` in `gate.rs`) is that line and not the gate's: the film doesn't lie the same under the camera from capture to capture, and a frame is a little bigger or smaller on its capture than the roll's gate. A side under the holder, in a fogged gap or lost in a dark picture is where the other sides and the gate put it; a side the roll's holder hides lies as the side across from it does, where the holder ends on its capture, and moves out until neither of its ends shows film. The holder gives such a side its place and never its direction, so it doesn't skew the frame. An axis with next to no steps on its two sides takes the middle of the holder's window, and a capture with none the roll's median turn. With no gate, the frame is what the holder's window shows.
    - **The crop** is the placed quad itself, a little inside its sides (`INSET` in `crop.rs`: an edge is a ramp a few pixels wide), so every crop of a run has the gate's shape and size to within what its captures' own lines give; it isn't trimmed to the format's aspect, which the frame's crop takes inside it when it renders (FR-GEO-02). Then, in order: a side past the capture's border comes back to it, keeping the frame's slope: a crop stays square to its frame even where that leaves a wedge of picture between it and the border; a side under the holder, or out on light past the film, comes back to where the film starts on half the capture's rows; no crop holds the holder or light where it reaches in over one of its sides, however ragged its edge: row by row, the side whose next row holds the biggest share of it moves in past it, and keeps a guard from it (`mask.rs`); and a side that came in off the holder moves in past the holder's lip, a narrow band around the opening, out of focus, which reads as film far denser than the picture beside it and ends at one depth all along the side (`place.rs`). The holder is told from a picture's highlights as dense by where it lies, reaching in from the capture's border; a highlight that touches it and goes on into the picture leaves the side where it was. `halid golden detect` counts the crops that hold any. A gate that covers the whole capture is no crop: the frame fills the capture.
    - **Taught** (FR-GEO-11): a frame whose corners were placed by hand and teach its run gives the run's gate its width and its height (the run's own slopes kept; with no gate, the frame's quad is the gate). The run's frames the run's gate places surely keep their place; each of the others is placed by the taught gate, every side where the gate puts it, and is unsure: its edges may lie elsewhere on its capture. The taught gate is part of the run's setup, so the run's cached detections are placed again; the roll's other runs are untouched.
    - **Edges for the hand** (FR-GEO-09): with each frame's corners, the few lines on its capture per side that could be the frame's edge: the heaviest peaks of the vote that seeks the side's own line, each the heaviest within a few units of it and none too faint (`LINES`, `APART_LINES` and `FAINT` in `gate.rs`), each fitted to its steps and as long as it was seen; and where the holder ends on a side it is in view, where a picture that runs on under it stops. The core keeps them for the session, beside the detections, and lays them out in the capture view.
    - **Sure or not:** a frame is sure when every side of it is seen, on a roll that measured the gate's width and its height. A side is seen when the capture shows it, or when it is hidden: the crop's side came in off the holder, the light or the capture's border, and the capture shows no strong line further in, where the frame could end instead. Every other frame is unsure, and its crop is to be checked: a frame with a side that only the gate puts there (the roll's word, not the capture's, and good only as far as the film lay the same), a frame on a roll with a dimension taken from the aspect, and a frame shown as the holder's window.
    - **The frame's corners:** the core writes each detection into the frame in every variant, except over corners placed by hand. They are derived, like the roll levels: not a change to undo, and an undo never brings back an older detection. A change of a frame's corners analyses its variant again.
    - **The base sample** of each frame (FR-CONV-02) is the film's just outside its edges as found, not outside its crop: the most common density there is the base's, whatever edge print, light or neighbouring frame is there too. With no film outside the frame in view, it is the film's thinnest common density. A frame with nothing around it (the film reaching the capture's border on every side) and no clear edge is the whole capture, unsure.
  - Render frames: the same source and look, and each frame's file, settings, revision and look digest (§9.4). The source carries the scan's flat-field and its optics: the k1 and mirror of its copy of its setup and its roll's format, which stage 3 needs. The shell reports each render's statistics back, with its capture's size, or why it failed, and the core drops a report older than the frame's revision. An analysis that finds no film base says so, and the variant shows it until one does.
  - Look for loaded scans' flat-field files at the places the core names, likeliest first: beside their RAW files by the name their setups give them, then under each folder above the RAWs that the setup's path names too, nearest first (`Z:\Photos\negatives\1\flat.RW2`, for a scan in `/Volumes/Archive/Photos/negatives/2`, is looked for at `/Volumes/Archive/Photos/negatives/1/flat.RW2`). It looks after a scan is read, imported or relinked, and when the scans' folders are looked for again. A file that isn't where its setup says, but is at one of those places, moved with the folder, or was saved on another computer or with the share mounted elsewhere; the shell reports the first place each was found at, and the core points the scans to it.
  - Set a folder's saved state aside, for start over: as the name the core gives, numbered if one is there, in every place it's kept, nothing deleted. The shell answers at once, and what asked for it replies with the core's answer to that: the shell holds the reply until then (`pending`, which the UI never sees).
  - Export a job's frames, when its turn comes: one job at a time, in order. The shell reports each frame as it starts and as it ends: written, kept both, skipped, replaced, or failed with its reason. Cancel an export: the shell stops after the frame being written, and reports the frames it never started as cancelled, so the job's count is what's in the folder.
- **Keyboard:** `keydown` → the active key map (by `code` and context) → an action ID → the UI dispatcher → `apply_action`. The UI never computes corrections itself.

### 9.4 Previews

- **Proxies:**
  - The **tile** proxy, about **1024 px** on the long edge: each frame's render from it gives the statistics and the thumbnail, and is what a view shows until its own size has come (below), and Edit's first render after a correction, under the frame's own size where that's on show.
  - The **detail** proxy, about **2560 px** on the long edge: Edit's, and the GPU's density.
  - Both are the frame's stage 1–2 output (decoded, flat-field corrected, in the working space), box-downsampled by a whole number and stored as half floats, uncompressed: the samples carry the sensor's noise, so compression saved little and cost more than the rest of making a proxy. Their error is far below a visible difference, and a frame renders the same from memory as from disk. A whole number makes them smaller than their names on most cameras: a 20 MP GX9's superpixels are 2592 px across, so its detail proxy is 1296 px and its tile 864.
  - The library and the roll navigator use **thumbnails** 360 px across their long edge (fewer if the tile proxy has fewer), the largest a thumbnail is shown: a 6×9 frame on the roll page, on a 2× screen. One size serves every place, since thumbnails are kept by look, offline too. Each is rendered per variant from the tile proxy, as a view of that size is (below), after the tile, and kept as a quality-90 JPEG. A thumbnail is named by a digest of the frame's look: its settings (not its state: accepting or skipping a frame keeps its thumbnail) and the variant's base, levels and film type, and the flat-field. A changed look is a new file, so the webview can cache thumbnails forever. They are kept for offline scans (FR-LIB-11): one of a look made at the size thumbnails had before serves until its frame renders again.
- **A view's own size:** every view that shows a frame large asks for it at the device pixels it covers, its box in CSS pixels times `devicePixelRatio`, with the box's edges on whole device pixels: Review's three layouts, crop mode, the frame's corners and the base eyedropper (unzoomed: their zoom, up to 8×, enlarges that, and the corners' lays the part in sight over it as a region), Edit's frame while it's all on screen (fit's sharp density on the GPU), and Edit's full-resolution tiles. The engine renders exactly that many, from the smallest source that has them, never more than the frame's own: the tile proxy, the detail proxy, else the decoded frame's level just above (as a region is, below). Shown one to one, the webview never resamples it: WebKit's own scaling kept about half the fine detail a Lanczos filter keeps, and a picture a pixel off its box is resampled across the whole frame. Until it first comes, the tile shows under it; after that, a new revision's picture replaces the one on show once it has loaded, so a frame rendered again never steps back to its tile. A final view at its own size is kept with the renders, so one fetched ahead is there when it's shown; one waiting its turn for the decoded frame takes it when it's made meanwhile. Thumbnails, Edit's detail under its own size and its tiles, and the navigator stay at their proxies' sizes.
  - **Edit's frame on the CPU,** while it's all on screen (fit, or zoomed out), is one picture at its own size over the detail, never tiles. It's asked for once the frame, its density key and its pixels have stayed the same for 150 ms, then at every revision, and its before (`\`) at once. Once it's on show, the next frame's is fetched at the size it will fit at, as the GPU's sharp density is (`ahead`, below): a step to it finds it made. Made from the decoded frame, it keeps its stage-5 density, for three views (the frame, its before, and the next frame's): a correction re-runs stages 6–10 only, from it, as the GPU does. At 2100 × 1400 that's 21–45 ms where making it again took 190–290 ms. The picture on show stays until the next one has come, so the frame doesn't go soft between corrections, and the detail under it isn't asked for again meanwhile. A new density key (a crop, a turn), size or before shows the detail until the frame at its own size has come.
  - **Resampling:** stage 3 for a view weighs the source with a Lanczos-3 window stretched to each output pixel's footprint, where the source has more pixels than the output: it keeps the detail the output can show and drops what would alias. A bilinear sample there kept about half the finest detail the screen can show. At the source's own scale (within 1%), it samples bilinearly, as a full-size export does, so 100% shows the export's pixels. An export at a long edge is made smaller the same way (§9.5).
  - Proxies are made when a frame is first analysed or rendered, at import, and tiles and thumbnails are rendered then too. All of it is cached on disk in the OS cache directory, not in the scan folder:

    ```
    proxies/<key>/tile.fcpx, detail.fcpx   the two proxies
    proxies/<key>/meta.json                what rendering needs from the RAW
    proxies/<key>/observe.json             what detection saw on it (its steps)
    proxies/<key>/detect.json              the frame placed on it in its roll's setup, with its film base sample
    keys/<digest of the RAW's path>        the key of that RAW's last proxies
    flats/<digest of its path>.json        a flat-field's exposure, as its check measured it
    thumbs/<scan>/<frame>/<look>-360.jpg   the thumbnails, by look and long edge
    ```

    The cache keeps to a size budget of 4 GB, the least recently used going first, and a frame keeps its latest few thumbnails. At start, what an older cache version left or never finished, and the thumbnails of scans no longer in the library, are deleted; a scan's proxies and thumbnails go when it's removed from the library (NFR-MEM-01's counterpart on disk).

    A proxy's key is a digest of its RAW file (path, size and modification time) and its flat-field's, so a changed file or flat makes new proxies. A frame read from the cache needs neither file decoded, only its size and date: a roll whose proxies are cached opens without reading its RAW files or its flat-field, which on a network share is most of the wait. A flat-field is decoded once while it's in use, however many frames ask for it at once. Its check (FR-LENS-03) keeps what it measured of the file's exposure, with a digest of the file's identity, and reads the file again only once that has changed: a check at open needs only its size and date. A RAW that's gone (its scan offline, FR-LIB-11) renders from the proxies it last had, found by its path under `keys/`: an offline frame shows in Review and Edit as it last was, at full preview size. What needs the RAW itself (zoomed regions, fit's sharp density, and on the CPU fit's own size where the detail proxy has too few pixels) waits until it's back. An observation holds a digest of the detection's version, and a detection one of it and the roll's setup (its format, its bounds, its frame size and where its frames lie); either is made again when that differs, and only the latest is kept: a roll whose other frames change places its frames again.
- **Density cache:** the stage 5 density buffer is kept in memory for the current strip and the next one, and apart from them for a few frames at detail size (Edit's, and the next it fetches), each with LRU eviction: stepping through a roll in Edit never takes the strip's room. Other frames rebuild it from their cached proxy when needed.
- **A correction keypress** re-bakes the active frame's per-channel lookup tables (stages 6–8) and runs stages 9–10 on that frame only: at tile size first, then at detail size for Edit, or at the frame's own size from its kept density where that's on show (§9.4, Edit's frame on the CPU). Targets: under 50 ms for the tile (NFR-PERF-01), under 100 ms for the detail (NFR-PERF-02).
- **Coalescing:** each frame has a render revision number. A frame has at most one render waiting; a newer revision replaces it, so holding a key never builds a backlog. An analysis goes ahead of the renders. One asked for again within 150 ms of the last for its variant waits until 150 ms have passed without another, for a second at most: a key held or a drag analyses the roll, and renders it again, once it stops, not at every step. The frames it changed render meanwhile, at the base and levels the roll had. A view's request goes first: while a detail, a before, a mode's view, or the GPU's density or look is being made for a view, each worker's next task waits for it, for up to 250 ms. A before or a mode's view asked for at an older revision than the frame's is out of date, and nothing is rendered: crop mode, closed by its commit, doesn't hold up the commit's own render.
- **Statistics:** each tile render reports, from every second pixel of its encoded output: a histogram per channel in 64 bins, the share of pixels clipped at black and at white (a channel at 0 or 1), and the mean luminance relative to middle grey, in EV. They drive the clipping warnings and the histogram. It also reports the levels in use (without the fine-tune), which locking a frame's levels takes; the points it drew (with the fine-tune), which Edit's levels view marks; and a histogram of the frame's uncorrected density, 0 to 2.2 D, for that view to mark them on.
- **Samplers** (§9.3), on the frame's own pixels:
  - Pick neutral takes the region of the final view at detail size, as stage 5's density (before the Lab steps) through the frame's levels: each channel's mean `N`, and its levels span.
  - The base eyedropper takes the region of the capture on the detail proxy (stage 2), and says what it lies on from frame detection's classes: the holder, light (a sprocket hole), or film, which is the picture inside the frame's corners and the rebate outside them. Its base is the region's most common film density, as a rebate's is.
- **Re-analysis:** a change to a frame's corners or its skip analyses its variant again: its statistics anew, the other frames' from the cache (statistics are kept by the geometry they were taken with, and a base sampled outside placed corners by the corners), then the roll's base and levels, and, if either changed, renders of every frame. A change to how a frame is framed (its perspective, straightening, crop, turns or flip) doesn't: the roll's statistics don't see it (FR-LVL-05), so that frame renders again alone.
- **Transport:** a Tauri custom URI scheme, which Windows serves as `http://fc.localhost/…`. Previews are sent as PNGs in the output colour space, stored rather than compressed: every sample as rendered, in about the time a copy takes (a 2108 × 1405 view in 3 ms, where a quality-90 JPEG took 21–32 ms and lost about half of a dark negative's finest detail). Each part of a path and each value in a query is percent-encoded. Requests are answered by two small pools of threads: one for those that wait, for something being made (a tile, a thumbnail, an embedded preview) or for the views to be answered first (a region, fit's sharp density, a view's own size); one for those worked out now (a detail, the GPU's density and look, a clipping mask, a listed folder's thumbnail, a flat-field's picture), so a wait never holds up the work.

  ```
  fc://localhost/preview/{scan}/{variant}/{frame}?size=tile|detail|WxH&rev=n[&before=auto|uncorrected][&view=frame|negative|capture]
  fc://localhost/ahead/{scan}/{variant}/{frame}?rev=n&size=WxH
  fc://localhost/region/{scan}/{variant}/{frame}?rev=n&rect=x,y,w,h&size=WxH[&before=auto|uncorrected][&view=negative|capture]
  fc://localhost/clip/{scan}/{variant}/{frame}?rev=n&end=shadows|highlights
  fc://localhost/thumb/{scan}/{frame}/{look}
  fc://localhost/embedded/{scan}/{frame}
  fc://localhost/listed/{folder}/{file}
  fc://localhost/flat/{path}
  ```

  - `preview`: a frame of the open variant at revision `rev`, which also busts the webview cache, at a proxy's size or at `W`×`H`, a view's own (above). A tile waits for its render, up to 5 s. A detail preview, a view's own size, and a before (`\`, FR-VIEW-01), are rendered on request, as are the other views. A view's own size asked for at an older revision than the frame's is out of date, and nothing is rendered. A picture that isn't there yet (a tile not rendered in time, a frame not yet analysed) is answered Not Found, and the view asks for it again when the frame's render lands. The query's options:
    - `before=auto`: the auto result, every correction off (the Lab steps, locked levels and the fine-tune), the geometry kept.
    - `before=uncorrected`: the plain inversion: as `auto`, but between fixed levels (0 to 1.5 D on every channel) instead of the frame's or the roll's auto levels, so the film's own colour and contrast show.
    - `view=frame`: the straightened frame, uncropped, turned and flipped as the output is (crop mode, FR-GEO-02).
    - `view=negative`: the whole capture as the negative it is, stage 2 balanced on its brightest light, nothing inverted (the frame's corners and the base eyedropper, FR-LENS-04, FR-CONV-03).
    - `view=capture`: the whole capture, converted.
  - `ahead`: the next frame's final view at `W`×`H`, the size it will fit at, on the CPU (Edit's frame on the CPU, above), made as a view's own size is and kept, so `preview` at that size finds it. Its decode doesn't take the place of the frame on show's.
  - `region`: part of the frame's final view at full resolution, for Edit's frame zoomed in larger than the light table (FR-VIEW-03). With the whole frame on screen, fit included, it shows at its own size instead (above), or on the GPU from a sharp density (GPU preview mode, below). `rect` is normalised to the final view as shown (turned and flipped), and `size` is the device pixels the tile covers: past 100% the frame's own, which the webview enlarges. Edit asks for 512 px tiles of what it shows, and half a tile round it, unless the detail preview (2560 px across the capture) has twice the pixels the screen shows. The preview is binned from the RAW and resampled at that size, so shown near one to one it looks soft. 100% is one full-resolution pixel per screen pixel. With `view=negative` or `view=capture`, it's part of the whole capture instead, `rect` normalised to it, for the corners' loupe and zoom (FR-GEO-10); the negative's balanced on the whole capture's brightest light, as the capture view is, not on the part's own. Crop mode's view (`view=frame`) has no regions.
    - Tiles show as whole sets: a set shows once every tile of it has loaded, never tile by tile. Until then the last whole set stays, while the frame's geometry is the same; otherwise what lies under it shows (the preview, or the GPU's draw).
    - Zoomed in past the preview, tiles are asked for at every revision. Otherwise once the frame has stayed unchanged for 150 ms: a frame being stepped would only queue them up. So a correction shows sharp, when its set has come, and the frame never goes soft in between.
    - The engine renders regions one at a time, behind every render a view is waiting on (tiles, details, the GPU's density and look, clipping masks), so they never slow a correction.
    - A tile asked for at an older revision than the frame's is out of date: nothing is rendered, and the view asks again at the revision it gets. A frame stepped quickly doesn't queue up tiles of the steps it passed.
    - The frame is decoded once with the pixels a view needs: the superpixel decode (the proxies': 2 × 2 photosites, 3 × 3 for X-Trans) when it has them, as at fit, else full resolution with the export's demosaic. Then it's halved by box averages down to about 1024 px across. Stages 3–5 and 6–10 run on the region alone, from the level just above its scale: below 100% a region doesn't sample every few pixels of the whole frame, which would alias, and it costs its own pixels. One decoded frame is kept, with its halvings, the one last asked for; the one before is dropped before the next is decoded. The next frame's sharp density (GPU preview mode, below) is decoded without taking its place.
    - Measured with `halid-engine`'s `region` example: on a 20 MP RW2, the first region (with the decode) takes 73 ms, then a 1060 × 780 view 11 ms and a quarter of it 5 ms, at 645 MB peak resident memory. On a synthetic 60 MP DNG: 133 ms, 24 ms and 8 ms, at 1.7 GB (NFR-MEM-01). A 24 MP NEF decodes in 147 ms as superpixels on the regions' two threads, and in 423 ms at full resolution.
  - `clip`: where the detail render clips at one end (a channel at 0 or at 1, as the statistics count it), as a PNG mask: opaque where it clips. Edit lays the clipping warnings' patterns through it (FR-VIEW-04).
  - `thumb`: a thumbnail by its look, waiting while that look is being rendered.
  - `embedded`: the preview embedded in the RAW file, shown until the frame's own render arrives (FR-IMP-03). An analysis makes them first for the frames it reads for the first time, all of them before any proxy, and a request waits for one being made: an import's grid fills at once (NFR-PERF-04). Which frames those are takes a look at each file, a round trip each on a network share: the looks are taken side by side, and hold up no request for another frame's preview.
  - `listed`: a file's embedded thumbnail in the folder `scan_folder` listed last, `folder` being its path as one part (FR-IMP-01). They were made with the listing, so nothing waits; any other folder's files aren't served.
  - `flat`: a flat-field file's picture, which `check_flat` makes from the read it checks and keeps before it replies, `path` being the file's path as one part (FR-IMP-06). It is the light the flat recorded as a positive, at most 512 px: its proxy decode balanced on its brightest light, nothing inverted, as `view=negative` shows a capture. Its falloff and dust show as they are, and so does a picture where there should be none. The last few files checked are served; any other file isn't.
- **Prefetch:** every tile of a scan is rendered when it opens, so the next strip is already there when you move to it (NFR-PERF-03). Review's Strip and Single layouts then fetch the next strip at its own size, which the engine keeps with the tiles and details, so it's sharp from the moment it shows. Edit loads the next frame's detail preview: on the GPU, its density, and at fit its sharp density once the frame on show is sharp.

#### GPU preview mode (FR-VIEW-05)

- **Where it runs:** in the webview, with **WebGL2**: Edit's frame only. Review's frames stay pictures. Edit's full-resolution regions (above) lie over the GPU's draw when zoomed in and the detail has fewer than twice the pixels the screen shows.
  - **At fit**, the whole frame on screen, the GPU draws from a sharp density in place of the detail's, under the same rule: once the frame has stayed at the same density key and screen size for 150 ms, the UI fetches its final view at the canvas's device pixels, made from the decoded frame's level just above them, and draws from it once it has all come: the canvas then has exactly the pixels it covers. Corrections only change the look, so they draw from it at once and stay sharp. The parity tests read back from the detail density.
    - **Ahead:** once the frame on show has its sharp density, or needs none, the next frame's is fetched at the zoom that frame will fit at: stepping on, it's drawn sharp from the start. The UI keeps two, the frame on show's and the next one's.
  - Rust never touches pixels per keypress. The UI fetches the frame's stage 5 density at detail size **once**, as a binary response from the preview protocol, and uploads it as a 32-bit float texture. Half-float would show visible banding after the print curve. A colour density goes over with a fourth channel, unused, and is uploaded as RGBA: Metal has no RGB float texture, so WebKit converted an RGB one first, and a 33 MB sharp density took about 36 ms to upload where RGBA takes 7 ms.
  - **Per keypress:** the UI fetches the frame's look at its new revision, as it would fetch a JPEG: the per-channel lookup table for stages 6–8 and stages 9–10's matrix and encoding. Rust bakes them with the CPU path's own code (`ConversionSettings::lut`, `output_transform`), so it stays the source of truth. A before is another look of the same density.
  - The shader only does the lookup (interpolated as `ChannelLut::eval` does), the 3×3 matrix (which holds stage 9's camera matrix and saturation) and the sRGB encoding: a small surface to keep in sync.
  - Two passes: the frame at the density's size into an 8-bit framebuffer (what the self-test and the parity tests read back), then that onto the canvas, mipmapped. The canvas is never larger than the density; the browser scales it up past that.

  ```
  fc://localhost/density/{scan}/{variant}/{frame}?key=k[&size=WxH[&ahead=1]]
  fc://localhost/look/{scan}/{variant}/{frame}?rev=n[&before=auto|uncorrected]
  ```

  - `key` is the frame's `FrameView.density`, a digest of what stage 5 depends on (its geometry, the base, the film type and B&W source, the flat-field and the optics): the UI fetches the density again only when it changes. It keeps three: the active frame's, the next one's (fetched ahead) and the last one's.
  - With `size`, fit's sharp density (above). Like a region it waits behind every render a view is waiting on, on the regions' threads, and asked for at a `key` the frame has moved on from it's out of date: nothing is made. With `ahead=1`, the next frame's: its decode isn't kept.
  - Both are little-endian (`halid_core::gpu`):
    - density: `FCDN`, then the version, width, height and channels (4, RGB and one unused, or 1 for B&W) as `u32`, then the values as `f32`, rows top first;
    - look: `FCLK`, then the version, channels, table size, output space and mono as `u32`, the matrix row by row, each channel's `d0` and `inv_step`, then the tables, all `f32`.
  - The webview's content security policy lets it fetch from `fc:` (`connect-src`).
- **Why not wgpu in Rust:** GPU work in Rust would still need a readback, JPEG encoding and IPC transfer on every keypress. That is most of the latency this mode exists to remove.
- **Why not WebGPU:** it isn't yet reliably available in all three system webviews.
- **Setting:** *Preview rendering* can be Auto (the default), GPU or CPU. The rule is the core's (`halid_state::preview`), from the setting and what the UI reports (`report_gpu`):
  - **The self-test**, at start-up and from Preferences: the renderer draws two patches the core sends (`gpu_fixtures`: C-41 and B&W, 64 × 48, reaching past both ends of the tables), reads them back, and the core compares them with its own render with §12's comparison and limits. It also times a 1600 × 1067 draw, which Preferences shows with the GPU's name: "PASSED · Apple M5 Pro · 1.4 ms per preview".
  - **Auto** uses the GPU once the self-test has passed. **GPU** uses it whenever WebGL2 works, passed or not. **CPU** never does.
  - **Falling back:** when previews end up on the CPU though the setting isn't CPU (no WebGL2, a failed self-test, a lost context), the header shows CPU PREVIEW. That can happen on WebKitGTK with some drivers.
  - **A lost context** falls back to the CPU at once, until a self-test passes again.
- **Always computed in Rust on a subsample**, whatever the mode: the histogram and the clipping statistics. A keypress still renders the tile on the CPU, for them and for Review.
- **Memory:** one density texture and one framebuffer, at detail size: about 25 MB for a 1700 × 1130 detail. The UI keeps three densities in memory.

### 9.5 Export

- **The core decides; the shell writes.** What an export includes, what each file is called, where it goes and what happens to a file already there are the core's rules (§6.9, §9.3). The export runner in `halid-engine` writes the frames it's given.
- **The same pixels as on screen.** A frame is exported from the description a render gets, and its settings come from the previews' own code: the same levels (its own when locked, its auto levels, or the roll's) from the same cached statistics. Previews and exports share one cache of proxies, statistics and flat-fields.
- **Each frame:**
  1. It is decoded at full resolution with the full demosaic (§8, stage 1).
  2. The flat-field and stages 3–5 follow, at a long edge's scale when one is set: made smaller with the views' Lanczos-3 window (§9.4), as a single bilinear sample per pixel aliased fine detail into false patterns.
  3. Stages 6–10 run strip by strip, straight into the file's encoder, so no full-size 16-bit buffer is ever held.

  Export always runs on the CPU (FR-VIEW-05).
- **A temporary file, then a rename.** Each file is written to a temporary file in the destination, then renamed. The rename applies the existing-file setting itself, so nothing can appear between a check and the write: Keep both takes the next free `_2`, `_3`; Skip leaves the file; Replace replaces it. A drive that can't rename only where no file is (exFAT on macOS) has the name made first, as an empty file, which fails where one is, and the rename then goes over it. Exported files get the usual permissions of a new file.
- **A bounded worker pool.** Exports have threads of their own: all but two of the cores. Frames start as a memory budget of 1.5 GB allows, each counted at 44 bytes per sensor pixel, as measured (docs/performance.md): a 24 MP frame about 1.05 GB, so frames over 18 MP are written one at a time, which is as fast, and smaller ones two or three at a time (NFR-MEM-01). At most one frame per four cores is written at a time, and always at least one. `RAYON_NUM_THREADS` stands in for another machine's cores, for exports as for previews.
- **The app stays usable** (FR-EXP-05). Between stages, a frame waits while a render a view is waiting on is in flight, as full-resolution regions do (§9.4).
- **Cancel** is checked between frames and between strips. A cancelled frame's temporary file goes.
- **Failures:** a full disk, a folder that can't be written to or a RAW file gone fails that frame, with its reason, and the others go on.

### 9.6 Data model

**Entities**

- **Roll**, the physical film: ID, name, stock, format, shot dates, film camera, film lens, notes, and its pick (a scan and a variant).
- **Scan**, one folder of RAW files: ID, roll ID, folder path, scan date, the library's scan setup it was shot with and a copy of that setup (FR-LENS-02), whether it was loaded upside down (`upsideDown`, FR-GEO-12, left out when not), and the frame list in file order.
- **Variant**, one set of corrections on a scan: ID, name, film type, B&W source channel, base (with each frame's scan exposure, FR-CONV-02), levels, a copy of its recipe (FR-ADJ-06), its roll's own neutral axis and a copy of its stock's (FR-LVL-07), strip position, and per-frame state. Per-frame state is the `LabCorrection` (the six steps), the accept/skip state, the frame's levels (Auto or Locked) and their fine-tune, and its geometry.
- **Scan setup:** name, flat-field, lens, magnification, k1, mirrored, and how many times its flat-field, k1 or mirror was edited (FR-LENS-02, -05, FR-GEO-03). A scan's copy has the count of the setup it took or last kept its own over. `ConversionSettings` is as in M0, without the retired adjustments.
- **Recipe:** name and an offset of the six Lab steps (FR-ADJ-06). The library also keeps, for each stock, the recipe last used with it.
- **Export preset:** name and every export setting (FR-EXP-08). The preferences name the one chosen last.
- **Undo:** each frame's undo history is kept in memory for the session and is not saved, as is the roll page's history of deleted variants.

**Where each lives**

| File | Location | Holds |
|---|---|---|
| `library.json` | App data directory | The rolls, the scans of each roll with their last known folder paths, and each roll's pick; and the flat-field files located elsewhere on this computer. |
| `scan.json` | `<scan>/.halid/` | The scan's record and frame list, a copy of its setup, its roll's ID, and a copy of the roll's metadata (FR-LIB-12). |
| `variants/<id>.json` | `<scan>/.halid/` | One variant's full conversion state. |
| `*.bak` | Beside each of those | The file each save replaced (FR-DATA-03). A file that can't be read is read from its `.bak`, with a notice (NFR-REL-02). |
| Stock catalog | Bundled with the app | Manufacturer, name, ISO, process and formats. Custom stocks are stored in the app's config directory. |
| `recipes.json`, `export-presets.json`, `keymap.json` | App config directory | The recipes (FR-ADJ-06), the export presets (FR-EXP-08) and the user's key map changes (FR-KEY-06), each with its own `schemaVersion`. |
| Log files | App log directory | The log (FR-HELP-04). |
| Proxies and thumbnails | OS cache directory | Kept while a scan is offline (FR-LIB-11). |

- **Stock copies.** A roll stores a copy of its stock's catalog entry (name, process, ISO), not just its ID, so a scan folder still describes itself in another library.
- **Two copies of roll metadata.** The library index is the working copy. If roll metadata is edited while a scan is offline, the library's version wins and is written back to `scan.json` when the folder comes back.
- **The scan's own setup.** A scan renders with its copy of its setup: the flat-field, k1 and mirror. Editing or deleting the library's setup never changes it; giving the scan a setup replaces the copy, and an edit since is asked about as the scan opens (FR-LENS-02).

**Examples**

`crates/halid-core/src/model/examples/` holds a `library.json`, a `scan.json` and a variant file, `variant.json`. A test reads each with the app's own types and writes it back, so they stay files the app can open.

- `neutralAxis` is the roll's own neutral axis (FR-LVL-07) from its last analysis, when it was clear, and `stockAxis` the copy of its stock's it took when it wasn't: `stock` and `setup` name where it came from, and `axis` is it. Each is an `offset` and a `slope` per channel against green, and either is left out when there is none.
- `levels: null` means the frame's levels are Auto: the roll's, or its own, as the variant's `levels.mode` says (FR-LVL-02). A Locked frame (FR-LVL-03) stores its own `lo` and `hi`.
- `fineTune` holds the black and white points set by hand (FR-ADJ-03): density offsets per channel, added to the frame's Lo and Hi.
- **Geometry** (§8 stage 3):
  - `corners`: the frame's four corners on the capture, top-left first, in full-resolution source pixels, and their `origin`: `detected`, `unsure` (detected, but the crop needs a check) or `placed` by hand.
  - `teaches`: the corners, placed by hand, teach the frame's run of the roll (FR-GEO-11); left out when not. One frame of a variant at most.
  - `perspective` is `auto` or `off` (FR-LENS-04).
  - `straighten` is in degrees, clockwise positive (FR-GEO-04). Like `rotate90`, it's in the frame's own orientation, before the flip, so a flip mirrors the frame and never tilts or turns it. Edit's controls show both as the output shows them: on a flipped output they read the other way.
  - `crop` is a rectangle `{x, y, w, h}` normalised to the straightened frame, at the format's aspect (FR-GEO-02); `null` is the largest one. It's in the frame's own orientation: a quarter turn turns it. (M2's `orientation`, a crop's own landscape or portrait, is gone: a file with one reads, and drops it.)
  - `rotate90` counts quarter turns clockwise, and `flip` mirrors the frame after them, as shown (FR-GEO-03). On a scan whose setup is `mirrored`, it undoes the scan's flip; on a scan `upsideDown`, the scan's half turn goes under them.
- A variant file lists every frame of its scan under `frames`; the example has one.
- **Each frame in `scan.json` records what its RAW file is** (`identity`: its size and EXIF capture time), so a file renamed outside the app is found again (FR-DATA-07). Whenever the shell reads a scan, and for a scan already read whenever the window gets focus, it lists the folder's RAW files with theirs, reading a file's capture time only when its size isn't the one its frame recorded, and the core matches them:
  - a frame whose file is there by name keeps it, and records what it is now (scans saved before M4 gain their identities this way);
  - a frame whose file is gone takes the one unnamed file with its identity, when exactly one has it and no other frame could take it;
  - any other frame is kept as it is, and shows as RAW MISSING.

  Files no frame takes don't become frames. A folder with no saved state holds a scan's RAW files when every frame finds its file there this way, and no file by a frame's name was captured at another time than the one the frame recorded, as another roll from the same camera can have the same names (FR-LIB-11).
- **IDs.** Roll and scan IDs travel with the folders (FR-LIB-12), so they carry 48 random bits: `r-` or `s-` and 12 hex digits. The examples shorten them. Variant IDs only need to be unique within their scan: `default` for a scan's first variant, `v-` and 8 hex digits for the others. A frame's ID is `f` and its 1-based file-order index (`f012`).
- **Format** is stored as `"35mm"`, `"half-frame"`, `"6x4.5"`, `"6x6"`, `"6x7"`, `"6x9"`, or `{"other": n}` with the frames per strip (§5.1).
- **Library cache.** Each scan entry in `library.json` also holds a `summary`: the scan date, the scan setup and the frame IDs, and each variant's ID, name, film type, each frame's state and its roll's own neutral axis, for the other rolls of its stock to learn from (FR-LVL-07). The library opens without reading every scan folder, and an offline scan still shows its progress (FR-LIB-11). The folder's files stay the source of truth: the summary is rebuilt whenever they are read.
- **Read-only folders** keep the same files under `<data dir>/scans/<hash of the folder's path>/`. For each file, the more recently written copy wins (FR-DATA-02).
- Scan setups live in the app's config directory (`setups.json`), the last used first, as do custom stocks (`stocks.json`). Scans reference setups by ID and keep a copy, which the library's summary of the scan carries too, so the roll page shows it offline. A setup's ID is random, as a scan's is, since the scan's folder carries it too (FR-LIB-12): no other setup, in this library or another, is given it, even once it's deleted, as the scans made with it still name it. A setup saved before `mirrored` existed, or a scan's copy of one, isn't mirrored.
- **Flat-field files** (FR-LENS-03): the core asks the shell to check each file a setup or a scan's copy uses when it first meets it (`check_flats` effect, `flats_checked` fact), and the shell checks them all again when it looks for the scans' folders (`check_scans()`): is it there, and how is it exposed? It answers the first for each file as soon as it knows, from a look at the file rather than a read of it, and the second once it has read it, or at once from the cache for a file unchanged since it was last read (§9.4). A scan's analyses and renders wait for the first, so none starts with a file that's gone, and none waits for one to be read. Its frames' files go to the shell meanwhile (`frame_files` effect): their embedded previews need no flat-field, and an import's grid asks for them at once. One missing from where its setup says is looked for beside the scan's RAWs by its name, then in the folders near them that its path names too (§9.3), and is found at the first place that has it, as if located there: when the scan is read or imported, when the window gets focus, and after a relink. So a scan saved on another computer, or with its share mounted elsewhere (`Z:` on Windows, `/Volumes/…` on macOS, `/mnt/…` on Linux), finds a flat-field kept beside it or in a folder near it. The path is taken apart whichever computer wrote it (macOS can't take a Windows path apart). Only those places are looked at, never the rest of the disk: a file at none of them is missing. "Locate…" for a flat-field points everything that used that file to its new place: the scan's copy, other scans' copies and the setup library. The library keeps the file's old path and its new one (`locatedFlats`), and a scan read later whose copy names the old path takes the new one, so the file is located once on each computer, not once a roll. Located again, what was located to its old place moves with it. A scan whose file is missing renders without it from its first render, shows FLAT-FIELD MISSING on its roll page and in its header, and comes back to it with "Locate…".
  - **In `scan.json`,** a flat-field file inside the scan's folder is kept by its path from the folder, its parts joined by `/` (`"flatField": "_1122942.RW2"`), so it is found wherever the folder goes: moved, or opened on another computer (FR-LIB-12). One elsewhere keeps its full path, as the library's setups and its summaries do. A full path to a file in the folder, as earlier M4 builds saved it, is read as it is, and the next save keeps it by its path from the folder.
  - A path is full when it starts with `/` or `\`, or with a drive letter and `:`, whichever computer reads it.
- The user's preferences live there too (`preferences.json`): the step sizes, the step convention, the key preset, and the export settings (`export`). A field the file leaves out keeps its default.
  - `preferences.json` has its own schema version. Version 1's D and colour step sizes were negative density; version 2's are print density at mid-grey (§5.2). Migrating drops the two, so they take the new defaults: there's no roll to convert them through.
- **The folder's name.** M0 to M3 kept a scan's files in `.filmconv/`. From M4 they're in `.halid/`: a folder with only `.filmconv/` is read from there, and its next save moves the folder to `.halid/`, so a scan only ever has one. The app's own directories are named `halid` from M4: the first time each is used, one that only has the old name, `film-converter`, is moved over, the cache included; one that can't be moved is used where it is.
- **One copy of Halid at a time.** Each copy reads the library once and writes all of it on every change, and its scans' files the same way, so two would write over each other's changes. The app holds a lock on `halid.lock` in its data directory while it runs, and a second copy doesn't start: its window says Halid is already open, and nothing is written (NFR-REL-03). A file system that can't lock at all isn't locked, and the log says so.
- **Files the app can't read** are never overwritten (NFR-REL-02), whichever file it is (the scan's, the library's, the config's):
  - A save refuses to replace a file of a newer `schemaVersion` than its own, and keeps the file it does replace as `.bak` when that one is a file of the app's (JSON with a `schemaVersion`), so a damaged file never takes the good copy's place.
  - A damaged file (one that doesn't parse, or doesn't hold what it should) is read from its `.bak`, which then takes its place; the damaged file is kept as `.damaged`, to look at. A file of a newer version never falls back to its `.bak`, and an unreadable one (its permissions) neither.
  - One of the app's own files that can't be read (the library, or a config file: newer, damaged with no usable `.bak`, or unreadable) stops the start: the window says which, with its path, and what to do (NFR-REL-03), and nothing is written.
  - With no usable `.bak`, the scan doesn't open, says why, and stays as it is: import and "Locate…" refuse its folder, and a library scan that reads so isn't offline, but can't be opened until it reads. Its roll page says why and where, with Show in folder; one that's damaged can start over (`start_over`, §9.3), and opening it shows its roll page. The warning is logged once per scan, not at every read.
- Migrating an M0 folder (schema v1 to v2) works like this:
  - `roll.json` becomes `scan.json` plus `variants/default.json`, and the old file is kept as `roll.json.v1`. M0's own fallback for read-only folders, `<data dir>/rolls/<hash>/roll.json`, is migrated the same way.
  - The roll and the scan get new IDs. The variant is named `default`, and the format defaults to 35mm.
  - The v1 `stock` string is matched against the catalog by name, and becomes a custom stock if there's no match.
  - `grid.activeFrame` becomes `strip.activeFrame`. `grid.pageSize` is dropped, because the strip length now comes from the format.
  - Importing a migrated folder into the library creates its roll.
  - The variant then goes on to v3, below.
- Migrating schema v2 (M1) to v3 (M2) runs file by file:
  - `scan.json` keeps its fields. A scan without a copy of its setup takes the library's setup of the same ID when it is loaded.
  - In each frame, `geometry.quad` becomes `corners` placed by hand, `fineRotate` becomes `straighten`, and `k1` and `adjust` are dropped (M1 had no way to set them). `lab` gains `s` at 0, and `fineTune` starts at none.
  - A v2 crop could have any aspect; from v3 on, the crop inside the corners keeps the format's (FR-GEO-02).
  - The variant gains `bwSource`, luminance.
  - A frame's flip comes after its quarter turns from v3 on (M1 flipped first). A flipped frame turned an odd number of times gains a half turn, which looks the same.
  - Each frame's D, C, M and Y steps change unit, from M1's negative density to print density at mid-grey (§5.2). They're converted through the levels the frame rendered with: its own when locked, else the roll's. The frame keeps its look, to the nearest step. With no levels saved, the steps stay as they are. M1's step sizes are assumed, because a folder doesn't record whether its user changed them.
  - The variant then goes on to v4, below.
- Migrating schema v3 (M2) to v4 (M3): `scan.json` doesn't change. v3 kept a frame's `straighten` as shown; v4 keeps it before the flip, like `rotate90`. A frame whose output was flipped, by its own flip or by its scan's mirror, has its `straighten` negated, so it looks the same. Whether the scan is mirrored is in its `scan.json`, so a variant file migrates with it.

### 9.7 Key libraries

The libraries chosen for a reason worth keeping, or chosen against. The rest are in `Cargo.toml` and `ui/package.json`.

| Need | Library | Note |
|---|---|---|
| RAW decode | `rawler` (0.8) | Pure Rust, LGPL-2.1. It decodes every FR-IMP-02 format, including CR3 and X-Trans RAF, except for three gaps: Nikon High Efficiency NEF (HE/HE★), Sony ARW compression 32766 (the A7 V's compressed modes), and cameras missing from its built-in database. See `docs/raw-coverage.md` (§14.1). |
| RAW fallback | LibRaw (FFI), or conversion to DNG | A plan, not built: only for the rawler gaps above. LibRaw (LGPL/CDDL) has the broadest camera coverage, but it hasn't been tested on those gaps. Until then, converting to DNG is the way round them. |
| Lens profiles (P2) | The lensfun database, read in Rust | The app parses lensfun's XML database and implements its distortion, vignetting and TCA models itself, so there is no C library to build on three platforms. The database is CC BY-SA 3.0: credit it in the About screen, and share any changes to it under the same license. Linking the LGPL-3.0 C library is still an acceptable fallback, if porting its lens-matching logic turns out to cost too much. |
| GPU previews | WebGL2 in the webview | Needs no library. Chosen over Rust-side wgpu (readback and IPC on every keypress) and WebGPU (not in every system webview) (§9.4). |
| EXIF / XMP | No crate of its own | `rawler` reads the RAW's EXIF; the `tiff` crate writes the EXIF IFD (a TIFF's, and the block in a JPEG's APP1); `jpeg-encoder` writes the APP segments; the XMP packet is a few lines of text. |

## 10. UI outline

These wireframes show structure only. The design itself is being done in Claude Design, from the brief in `docs/design/claude-design-prompt.md`. M2's screens (the Edit tabs, crop mode, frame corners, sampling, zoom, the setup library, relinking and preferences) are briefed in `docs/design/claude-design-prompt-m2.md`, and M3's export screens (the Export tab, the export dialog and the queue) in `docs/design/claude-design-prompt-m3.md`; the approved v7 is in `docs/design/handoff`. **Once approved, the Claude Design output in `docs/design/` supersedes these wireframes.** M4 has no design pass: its screens (the welcome, Help and About, the flat-field guide, the Keys section of Preferences, the high-contrast theme) are built from that design system and reviewed in their pull requests.

### Visual direction

- **Black and monochrome.** Near-black backgrounds, with greys for text, lines and inactive controls. The only color on screen is the photos and one accent.
- **One accent: orange,** used sparingly: keyboard focus, the active-frame marker, primary actions, and values that differ from their default (non-zero steps, for example).
- **No orange touching the photos.** No orange borders, glows or fills around or behind a frame.
  - A saturated color next to a photo changes how its colors look. Orange makes a photo look cooler, which biases every C/M/Y judgment.
  - The active frame is marked on the film edge instead, with a thin neutral line a few pixels clear of the picture (Review, and Edit's filmstrip). Edit shows the frame itself alone on the surround (§5.1).
  - Anything drawn on a photo (a crop box, handles, corners, sample rectangles, clipping patterns) is neutral white with a dark outline.
  - The one exception to "photos and orange": small colour-hint dots on the correction keys, which show which way each key moves the colour (cyan or red, and so on). They sit on the Lab tab's step buttons and on the keys Preferences and the welcome draw: never next to a photo.
- **Surround.** Photos sit on black by default. A black surround makes photos look lighter and flatter than they will print, so FR-VIEW-06 offers dark grey and mid grey for color-critical work.
- **Film is the visual language.**
  - Frames sit in black film strips: sprocket holes on 35mm, a plain edge on 120.
  - Edge print (frame numbers such as `12` and `12A`, the stock name, and Review's corrections on the edge) is in a muted orange, like real edge markings. Only the active frame's marker and number there are in the accent.
  - A skipped frame is struck out on the film, as a lab strikes a frame out on a sleeve: its number in the edge print is struck through, and SKIPPED takes the place of the film's own ("17A"), in Review, the library's strips, the full-size sleeve page and the roll page. Its picture isn't dimmed and nothing is drawn on it. Edit, with no edge print, says it in the frame panel, and the small sleeve pages count it in their caption.
  - Restrained, not skeuomorphic.
- **Type.** Tabular or monospace figures for step readouts, dates and counts. States are always written as text (AUTO, CORRECTED, ACCEPTED, SKIPPED), never shown by color alone (NFR-ACC-01).
- **Headers are readouts, the same on every page.** A small caps label over each value, set apart by space alone: no lines between them, no boxes round keys or notes.
  - A key is a plain letter beside its label (*Sort S*), and a setting is a menu: its value, then ▾.
  - Notes that need attention are plain caps (NO FLAT-FIELD, OFFLINE).
  - The small caps label is set one way wherever it names what's beside it: over a readout's value, heading a group, a section or a month, the import's steps. It's the type scale's `label`.
  - Back is a `‹` first, the shortcut sheet's `?` last, and the header's buttons have no border, except the orange primary.
- **Dark only.** There is no light theme. The high-contrast theme (NFR-ACC-01) is a brighter variant of the same palette.
- **Display (NFR-ACC-01).**
  - The theme is Auto, Standard or High contrast. Auto is high contrast while the system asks for more contrast.
  - In the standard theme, every text a reader needs (names, values, notes, key hints, readouts) is 4.5:1 or more, as WCAG AA asks. Small caps labels are 3:1 or more, and so are marks that are seen but not read: a separator, an outline, the roll navigator's ticks.
  - High contrast has a black ground, brighter lines, every text grey at 7:1 or more, and a 2 px focus ring. What touches a photo doesn't change: the surrounds, the marks drawn on it, and the negative's own colours.
  - The UI's scale is 100% to 200%, in steps of 25, and it is the webview's zoom. Preferences sets it, and so does the palette: bigger, smaller, or back to 100%, saying the new scale and where Preferences keeps it. No key changes it: `Ctrl =` and `Ctrl −` are Edit's picture zoom, and the scale is set once and left.
  - Every page is made to fit 960×500 CSS pixels: a 1920×1080 screen at 200%, less the system's bars. The window's minimum is that size at the UI's scale, less the window's own bars where the screen is smaller. A window the minimum grows past the screen's edge moves back onto it, no further than it must.
  - Where a bar runs out of room, its key hints or its labels drop from the end, whole. Its actions stay.
  - A date's calendar opens whole where its column has room. Where it hasn't, its field and the day under its cursor stay in sight as the cursor moves.
  - A field's list (the film stocks, a date's calendar, a camera's or lens's earlier names) closes as soon as focus leaves the field, by `Tab`, `Shift+Tab` or a click elsewhere, so it covers none of the stops `Tab` goes to next. Leaving takes nothing from the list, as `Esc` doesn't.
- **The key-hint line** runs along the bottom of every page: Help (`⌘?` on macOS, `F1` elsewhere; FR-HELP-03) first, then the page's keys, then the status line, then the exports' progress (§10.6).
  - **The status line** holds the last message, like a lab scanner's status display: a refusal and why, an error, or a short confirmation. It stays until the next message replaces it, or the page changes, as a message is about the page it was said on.
  - It keeps its place, at least a quarter of the line, and the page's hints give way to it. A message too long for it is cut off, and shows whole as a tip when it's hovered or reached with `Tab`.
  - It shows over a dialog's dimmed backdrop, so what a dialog says is read there too.
  - With keyboard focus on a control that has a tip, it says the tip, in two lines of small type, so the tip covers none of the controls `Tab` goes to next. It takes two thirds of the line then, and the page's hints give way. The tip goes when focus leaves the control, and a new message takes its place. The pointer on a label still shows the tip under it.
  - A message that tells the person to do something names its key from the key map.
  - **Toasts** are only for events that carry an action: a finished export with *Show what failed* (§10.6), and an update ready to install (NFR-DIST-02). They stack at the bottom right and take no keys.

### 10.1 Scanning view (Review)

Review in its Overview layout, showing one of the scan's strips, cut as it would be for a sleeve (§5.1). The active frame is marked on the edge (`^14`). Under each frame, the edge print carries its number and non-zero corrections, and a caption its state and EV. The header and the bottom bar are readouts, a small label over each value: the bar holds the active frame's number, state and corrections, the exposure verdict, the histogram, the roll navigator and the export button.

```
+--------------------------------------------------------------------------------------------+
|  ROLL                   STOCK      SCAN        PROCESS NOTES      VIEW Z LAYOUT V ACCEPTED |
|‹ Portra 400 · Aug 2026  Portra 400 2 · neutral C-41    NO FLAT    Review Overview 14/36    |
+--------------------------------------------------------------------------------------------+
|  o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o |
|   +----------+  +----------+  +----------+  +----------+  +----------+  +----------+       |
|   |          |  |          |  |          |  |          |  |          |  |          |       |
|   |    13    |  |    14    |  |    15    |  |    16    |  |    17    |  |    18    |       |
|   |          |  |          |  |          |  |          |  |          |  |          |       |
|   +----------+  +----------+  +----------+  +----------+  +----------+  +----------+       |
|  o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o   o |
|   13 D+2… 13A   ^14 C+1 14A   15      15A   16      16A   17      17A   18      18A        |
|   ACC     +0.1  COR     −0.3  AUTO    +0.8  AUTO    ±0.0  SKIP          AUTO    −0.2       |
+--------------------------------------------------------------------------------------------+
| FRAME |STATE     |STEPS |EXPOSURE        |HISTOGRAM|ROLL · STRIP 3/6 · 13–18   |           |
|  ^14  |CORRECTED |C+1   |Balanced −0.3 EV|.:|||::.|######[#o....]......        | [Export]  |
|       |          |      |No clipping     |         |                           |           |
+--------------------------------------------------------------------------------------------+
| ← → frame   ↑↓ strip   Enter accept   X skip   Z edit   N next to decide   ⇧Enter strip    |
+--------------------------------------------------------------------------------------------+
```

- `V` cycles to the Strip layout (a page of 2 or 3 frames from one strip, §5.1) and the Single layout, each as large as the window allows, with the same header and bar. Single has no caption: the bar says its frame's state and EV.
- On B&W rolls the corrections show only `D` and `K`.
- No key changes a frame's settings here (FR-LAB-20); `Ctrl+Z` takes back an accept or a skip. The corrections, carrying steps over, pasting, their undo, and the large readout of the six steps are in Edit (§10.2).
- State badges are text. Abbreviations in the wireframe stand for AUTO, CORRECTED, ACCEPTED and SKIPPED.

### 10.2 Detail view (Edit, `Z`)

```
+--------------------------------------------------------------------------------------------+
| < Portra 400 · Aug 2026   Scan 2 · neutral   C-41   Levels: Roll        14/36 accepted     |
+------------------------------------------------------------------+-------------------------+
|                                                                  | histogram  R  G  B      |
|                                                                  |  .:|||::.  .:||:.  .:|. |
|              frame 14, as large as the window allows             | Lab Base Levels Frame Ex|
|              (fit / 100% / zoom, before/after)                   | TONE       COLOUR       |
|                                                                  |  D  K  S    C  M  Y     |
|                                                                  |  0  0 +2   +1  0  0     |
|                                                                  | (or the tab's controls) |
|                                                                  +-------------------------+
|                                                                  | FRAME 14 CORR  ZOOM − + |
|                                                                  | EV −0.3   CORNERS DETECT|
|                                                                  | No clipping             |
|                                                                  | roll navigator          |
+------------------------------------------------------------------+                         |
| o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o | Accept  Prev  Skip  Auto|
| [12][13] ^[14] [15][16] [17][18][19] ...   filmstrip (V)          |                         |
+------------------------------------------------------------------+-------------------------+
| key-hint line                                                                              |
+--------------------------------------------------------------------------------------------+
```

- **The sidebar** sits to the right of the light table. It is 380 px wide by default, can be dragged between 320 and 560 px, and `Ctrl+B` hides it. Hidden, its readouts stay on a line under the light table, on the surround and never on the picture: the frame's number, state, steps, EV and verdict, in the neutral white of the marks drawn on a photo, with the zoom's readout at its end.
- **The filmstrip** runs under the light table, as wide as it, not under the sidebar: the roll as one length of film, drawn as the library draws film (sprockets on 35mm, a plain edge on 120) and in the middle while it's shorter than the light table, with Review's thumbnails, so a correction shows on its frame there too. The active frame is marked as Review marks it, on the edge and with a thin neutral line, and stays in the middle as the frames change; a click goes to a frame, `Shift` and a click selects up to it (FR-ROLL-03), and a mouse's wheel moves along the roll. `V` hides and shows it, in Edit and its modes, and Preferences keeps the choice: it's shown at first. A window under 700 CSS px high leaves it out, keeping that height for the picture, and `V` there says there's no room.
  - Why it's there, and what it costs: Edit was made to show the frame alone, as other frames' colours beside it pull the eye when colour is judged. The filmstrip keeps that where it matters: the surround still runs all round the picture, and the film sits past it, on the app's ground. What it adds is where the frame is in the roll, at a glance, and a click to any other. It takes height from the picture: little or none for a 35mm frame on a 16:10 laptop screen, where the width limits it, and a fifth to a quarter for 120 or a frame turned upright. `V` gives that back, and the frame alone, for a critical look.
  - It goes under the picture, as Lightroom's and darktable's do, not down a side as Capture One's browser can: under, it costs nothing to the most common case, 35mm on a laptop, and it leaves the sidebar its height.
- **Top to bottom:** the histogram (on the Levels tab, the density with the black and white points drawn on it); the tabs, the open one underlined in neutral white, with an orange dot on each that has changes and, under them, the open tab's changes in short ("LV Locked  BK +0.03"), both staying in sight while the tab's controls scroll; the tab's controls, each group under a heading with a rule, as the Lab tab's TONE and COLOUR are; and the frame panel.
- **Tabs,** on keys `1`–`5`:
  - **Lab:** the six steps, in a TONE panel (D, K, S) and a COLOUR panel (C, M, Y) with Pick neutral (`G`, FR-LAB-18) and Reset colour; on a B&W roll, D and K alone (FR-LAB-13). The Lab keys (§7.2) work here: Edit is where corrections are made (§5.1).
  - **Base:** Auto or Manual, the base's density, and the eyedropper (FR-CONV-03).
  - **Levels:** this frame's auto levels, Auto or Locked; the clip points for all frames; and the black and white points by hand (FR-LVL-03, -04, FR-ADJ-03).
  - **Frame:** the corners, detected or placed, and, placed, whether the frame is the frame reference for the frames to check (FR-GEO-11); perspective; straighten; rotate and flip; and the crop (FR-GEO-01–04, FR-LENS-04).
  - **Export:** the export settings (§10.6), and "Export this frame…" (`Ctrl+Shift+E`) and "Export roll…" (`Ctrl+E`).
- **Controls that change every frame** of the variant carry an "ALL" tag.
- **Modes.** Crop, the frame's corners and sampling a region take over the light table, with a bar that says what `Enter` and `Esc` do (§7.4). Meanwhile the frame panel's buttons are greyed out: their keys are the mode's.
  - **Crop** (`C`): the arrows move the box (`Shift` ×10). `Alt+arrow` pushes that edge out and `Alt+Shift+arrow` pulls it in (FR-GEO-07). `,` / `.` straighten by 0.1° (`Shift` 1°). `Backspace` goes back to the detected frame.
  - **The frame's corners** (`Shift+C`, or the Frame tab's Edit corners…): a handle at each corner and at each side's middle. `Tab` / `Shift+Tab` go round them, and the arrows move the selected one a pixel (`Shift` ×10), a side only square to itself (FR-GEO-10). The edges detection found show faintly: a handle let go near one goes onto it, unless `Alt` is held, and `=` / `−` step the selected side to the next one out or in (FR-GEO-09). `Ctrl+=` / `Ctrl+−` zoom on the selected handle: the capture enlarged, and over it the part in sight from the RAW (`region`, §9.4) once the view has stayed put for 150 ms. `N` shows the negative or the converted image. `Backspace` goes back to the detected corners.
    - **Its loupe** magnifies the selected corner or side 5×, unzoomed. It shows the capture from its full resolution, a full-resolution pixel about a screen pixel across: the drawn capture magnified while a corner moves, and over it the part in sight from the RAW (`region`, §9.4) once the corner has stayed put for 150 ms. It never covers a handle or the light table's own controls, and keeps clear of the handle it shows, so what it zooms in on stays in sight. It may sit anywhere on the light table, beside the capture too: at the top right, as the design has it, or else the first spot free of the table's other corners, the middles of its edges, then its centre.
    - It keeps its spot while that stays free, so a drag moves it only when a handle comes under it, and never back and forth. Where no spot is free, it is smaller (176, then 132, then 88 px) and grows back only once a larger one is well clear; with room for none, it isn't shown.
  - **Sampling a region** (the base eyedropper, Pick neutral): the arrows move the rectangle, `Alt+arrow` grows it and `Alt+Shift+arrow` shrinks it. `Ctrl+=` / `Ctrl+−` zoom. In the eyedropper, `N` shows the negative or the converted image.
  - **Undo in a mode:** `Ctrl+Z` / `Ctrl+Shift+Z` undo and redo the mode's own steps, newest first, back to where it opened. A step is a drag of the mouse, a run of one key (held, or pressed again within a second, as in FR-LAB-11), or `Backspace`. In crop mode a run of straightening is one too: it applies at once, so the frame's own undo takes it back, by the run, so never a change made in the sidebar since; that one stays, and the step goes. How the view shows (`N`, the zoom) isn't a step. `Enter` applies the result as one change, which `Ctrl+Z` in Edit undoes; the frame's changes from before the mode are undone there, not in the mode.
- **The frame panel** is pinned at the bottom of the sidebar on every tab.
- **Focus.** `Tab` is a console's: it moves focus from the image into the open tab's controls (`Shift+Tab` from the end), and goes round them. On the Lab tab they are the step buttons, Pick neutral, Reset colour and Save as recipe. Accept, the tabs and the zoom aren't on its round: they keep their keys. `Esc` sends focus back to the image.

### 10.3 Library

The **strips layout** (FR-LIB-07): each roll's strip scrolls sideways (a sideways swipe or Shift and the wheel on any), and rolls stack vertically. On the selected roll, `h` `l` (`←` `→`) mark a frame, ▲ and its number in the accent as Review marks its frame, and the strip follows it; the first press marks the first frame. `o` opens Review at the marked frame, or where the roll was left when none is marked; opening a scan clears the mark.

- **The header** is a row of readouts, as on every page: *Library* over the count of rolls and their frames ("1,200 rolls · 10,800 frames"; while a search or a filter leaves some out, "2 of 6 rolls · 48 frames"), then *In progress*, how many rolls of the whole library have frames neither accepted nor skipped (*None* when none): a click shows only them, and another every roll again. Then *Layout* (strips or sleeves, `V`), *Sort* (`S`), *Search* (`/`) and *Filter* (`f`), then *Import*. As the window narrows, the search field gives way first.
- **The filter bar**, at the top of the view, under the header and any banner, is one line that scrolls sideways when it doesn't fit, fading out at the edge that runs on. Each filter (*Process*, *Format*, *Status*, *Stock*, *Camera*, *Year*) is a menu marked ▾, as the header's *Sort* is, with no box, its value in the accent when it isn't *All*; each is one `Tab` stop, and while the bar is open they are the view's first, so `Tab` goes into the filters before the rolls. The header's *Filter* names the row, so it has no label of its own: Clear comes first, greyed out with no filters and no search, otherwise with the filters' count in the accent ("Clear 2"); it clears the search too.
- **The key-hint line** leads with the keys nobody guesses: search, filters, the layout, the roll page, the scan and the sleeve. The keys that move the selection (`j` `k`, `h` `l`, `gg` `G`, `[` `]`) are learnt on the first press, so a narrow window drops them first.
- **No rolls match** says what is filtering (the search, and each filter on), above *Clear filters and search*.
- A long roll name is shortened, on its row and its sleeve page's caption, so its progress and *Locate…* stay in view.
- **A roll's progress** ends its line: Review's roll navigator, a tick a frame grouped by strip (tall accepted, half corrected, low auto, hollow skipped), then the counts ("14/35 accepted · 1 skipped"). A click on a tick marks its frame; a marked frame's strip is outlined in the accent, as in Review. Below 1024 px wide the ticks give way and the counts stay.
- **A skipped frame** is struck out on its edge print (§10), on the strips and the full-size sleeve page: its number struck through and SKIPPED in place of the film's own ("3A"). The small sleeve pages have no edge print; their caption counts the skipped frames.
- **The focused roll is the selected roll:** Tab to a roll's name selects it, and while a roll has focus, the keys that move the selection (`j` `k`, arrows) take the focus with it, so ↵ opens the roll that's marked. A roll pressed with the pointer is selected where it lies, even one the edge cuts: the list doesn't scroll under the press, so a click or a double-click lands on what it pressed.
- **The selected roll** has keys of its own besides opening it: `Shift+L` is *Locate…* while it's offline, and `Shift+Backspace` removes it from the library, asking first in a dialog over the library (on the roll page, the same key removes a scan).
- **Offline rolls** (FR-LIB-11) show their cached thumbnails, and "Locate…" (on the row, `Shift+L` on the selected roll, and on the roll page's banner) opens the system's folder picker at where the roll was last seen. A drive not connected, or a folder gone with several rolls, is one banner under the header (DRIVE NOT CONNECTED or FOLDER NOT FOUND, its path, how many rolls) with one "Locate…", for the first of them; their rows keep OFFLINE and say where ("on ARCHIVE-02"), with no "Locate…" of their own. Then: the status line says when it's back; **RELINKED**, listing the other offline scans found where they moved with it; **NOT THIS SCAN**, with the scan expected and what the folder holds, "Import as a new scan instead" and "Choose another folder… ↵"; or the status line says when its RAW files got its saved state.
- **At scale** (NFR-PERF-08): both layouts draw only the rolls near the screen, placed by one layout of the whole list, so keys move to any roll and scroll it into view. Thumbnails come from the cache, by look; a frame's embedded preview is fetched only where there is no thumbnail yet; and rolls that come into view while the list is flung past draw plain frames until it settles.

```
+--------------------------------------------------------------------------------------------+
| LIBRARY           IN PROGRESS  LAYOUT V   SORT S       SEARCH /       FILTER f          ?  |
| 6 rolls · 168 fr. 2            Strips ▾   Shot date ▾  Names, ...     None ▾   Import ⌘I   |
+--------------------------------------------------------------------------------------------+
| Portra 400 · Aug 2026   Kodak Portra 400 · 35mm · 12-19 Aug 2026 · 2 scans · 36/36         |
| o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o   |
| [ 1 ][ 2 ][ 3 ][ 4 ][ 5 ][ 6 ][ 7 ][ 8 ][ 9 ][10 ][11 ][12 ][13 ][14 ][15 ] ...  -->       |
| o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o  o   |
|                                                                                            |
| HP5 · Jul 2026          Ilford HP5 Plus · 120 6x6 · 3 Jul 2026 · 1 scan · 12/12            |
| [   1  ][   2  ][   3  ][   4  ][   5  ][   6  ][   7  ] ...  -->                          |
|                                                                                            |
| Tri-X · Jun 2026        Kodak Tri-X 400 · 35mm · OFFLINE (folder not found)                |
| [ 1 ][ 2 ][ 3 ][ 4 ][ 5 ][ 6 ][ 7 ][ 8 ] ...   (cached thumbnails)   [Locate...]           |
+--------------------------------------------------------------------------------------------+
```

The **sleeves layout** (FR-LIB-08): each roll as a binder page, with 6 frames per row for 35mm and 3 for 6×6, the page's box round its film. `j` `k` go to the page in the row below or above whose middle is nearest, and stay put on the last or first row; `h` `l` go to the next or previous page.

```
+--------------------------------------------------------------------------------------------+
| LIBRARY           IN PROGRESS  LAYOUT V   SORT S       SEARCH /       FILTER f          ?  |
| 6 rolls · 168 fr. 2            Sleeves ▾  Shot date ▾  Names, ...     None ▾  Import ⌘I    |
+--------------------------------------------------------------------------------------------+
|  +--------------------------+  +--------------------------+  +--------------------------+  |
|  | [ 1][ 2][ 3][ 4][ 5][ 6] |  | [ 1 ][ 2 ][ 3 ]          |  | [ 1][ 2][ 3][ 4][ 5][ 6] |  |
|  | [ 7][ 8][ 9][10][11][12] |  | [ 4 ][ 5 ][ 6 ]          |  | [ 7][ 8][ 9][10][11][12] |  |
|  | ...                      |  | [ 7 ][ 8 ][ 9 ]          |  | ...                      |  |
|  | [31][32][33][34][35][36] |  | [10 ][11 ][12 ]          |  |                          |  |
|  +--------------------------+  +--------------------------+  +--------------------------+  |
|   Portra 400 · Aug 2026         HP5 · Jul 2026                Tri-X · Jun 2026  OFFLINE    |
+--------------------------------------------------------------------------------------------+
```

### 10.4 Roll page (FR-LIB-13)

The page leads with pictures, as a lab scanner's order screen leads with the frames: the selected variant's strip comes first, above the fold at 960×500, with its name and a PICK badge when it's the pick. The header is a row of readouts, as on every page: the roll, its stock, format and shot dates, its notes (OFFLINE), and how far the selected variant is (*Accepted*, *Skipped*), then *Export…* and *Open*. One variant is the page's subject: the strip, the header's progress, the Conversion section, *Open* and *Export…* all follow the selection, which starts on the pick (FR-VER-03). `j` / `k` move it, and the page scrolls to keep its row in sight.

The Conversion section sits under the strip and names the variant it changes ("CONVERSION · SCAN 2 · WARM · ALL 36 FRAMES"): its process, its B&W source channel (on B&W rolls, with a line on what each does), whether its auto levels come from the whole roll or each frame, and its recipe. An offline scan's settings are in its folder: the section says so. `C` goes into it, and `Esc` comes back out.

- **The scans** are groups, not boxed cards. Each scan's line says its name, its date, its problems (OFFLINE, UNREADABLE, NO FLAT-FIELD, FLAT-FIELD MISSING) and its frames. Under it are what it's made with and its buttons (*Change setup…*, *Bring back…*, *Remove scan…*), without borders, then its variants. Each variant row says how far it is ("12/34 accepted · 2 skipped", of the frames not skipped). The banner names every scan with a problem, not only the first.
- **The page's headings** (the strip's, ROLL and SCANS) are Edit's group headings, with a rule after them. PICK is an outline badge, so it isn't read as a frame's ACCEPTED.
- **One density:** the ROLL form under Conversion takes its deck's rhythm: the same label size and column, the same control heights and space between rows, on one left edge. The import's own form, a narrow panel with each label over its field, keeps its roomier one.
- **Variants:** `N` adds one from auto, `Ctrl+⇧+D` duplicates the selected one (in Review, the one on show, and goes on with the copy), and `R` or `F2` renames it in place (`↵` keeps the name, `Esc` doesn't). `⌫` deletes the selected one, after asking, and `Ctrl+Z` brings it back.
- **Remove scan…** (`⇧⌫`) asks first: nothing is deleted, and if the scan holds the pick, the dialog names the variant that takes it. On a roll with one scan the button says *Remove roll…*, as that is what it does.
- **The key-hint line** follows focus: the page's keys, or the focused field's, list's or control's while one has them. *Format* is one Tab stop, changed with `↑` `↓`.
- **Switching scans** keeps the frame number (FR-VER-04): opening another scan or variant of the roll opens it on the frame last shown, by way of the roll page too.

```
+--------------------------------------------------------------------------------------------+
|   ROLL                   STOCK             FORMAT  SHOT            ACCEPTED SKIPPED  ?     |
| < Portra 400 · Aug 2026  Kodak Portra 400  35mm    12–19 Aug 2026  12/34    2              |
|                                            Export... ⌘E   [Open Scan 2 · warm ↵]           |
+--------------------------------------------------------------------------------------------+
| SCAN 2 · WARM                                                                              |
| [ the selected variant's frames, as a strip ................................. ]            |
+----------------------------------------------+---------------------------------------------+
| CONVERSION · SCAN 2 · WARM · ALL 36 FRAMES   | SCANS                                       |
| Process     [C-41] B&W                       |  Scan 2 · 2 Sep 2026 · LED panel  flat-field|
| Auto levels [Whole roll] Each frame          |    neutral  PICK   36 accepted              |
| Recipe      [None]                           |  > warm            12/34 accepted · 2 skip. |
|                                              |  Scan 1 · 21 Aug 2026 · light box  OFFLINE  |
| ROLL                                         |      default       36 accepted              |
| Name        [Portra 400 · Aug 2026]          |  [New scan...] [New from auto] [Duplicate]  |
| Film stock  [Kodak Portra 400 · C-41 · 400]  |  [Rename] [Set as pick] [Delete variant...] |
| Format      [35mm] Half 6x4.5 6x6 6x7 6x9    |                                             |
| Shot, Roll on day, Camera, Lens, Notes       |                                             |
+----------------------------------------------+---------------------------------------------+
```

### 10.5 Preferences

A compact sheet, opened with `Ctrl+,`, from the command palette, or on macOS from *Preferences…* in the app menu, which holds `⌘,`, and worked with the same keys as Edit's controls. Its groups follow what they're for, each under its heading. The first control takes the focus as it opens, so its keys work at once: the theme, whose change shows at once and goes back as easily, so a stray key never changes what the keys do. `Esc` closes Preferences from there; once `Tab` has moved on, it lets go of a control first (§7.4).

- DISPLAY & PREVIEW: the theme (Auto, Standard or High contrast) and the UI scale, 100% to 200% (NFR-ACC-01); whether Edit shows its filmstrip, which `V` changes too (FR-LAB-01); what before/after (`\`) shows, the auto result or the uncorrected inversion (FR-VIEW-01); and preview rendering, Auto, GPU or CPU, with the GPU self-test's result (FR-VIEW-05).
- KEYS, how the hands work: the key preset, Letters or Numpad (FR-KEY-02); *Change keys…*, the key map in use, each action with its keys, to rebind, reset, export or import (FR-KEY-06), grouped as the shortcut sheet groups them and the rest by where they work (the recipe library, import, *Paste settings*), the actions of a place that has only one under OTHER, a row naming where it works unless its group's title does; and the correction keys the preset gives, drawn as the Lab tab lays them out: TONE and COLOUR side by side, each step's `+` key over its `−` key, its colour hint showing which way it moves the picture and its tip saying so, and a key that's the user's rather than the preset's in the accent. Under each side, its sign setting, named for what `+` does: *+D makes the picture* darker or lighter, *+C makes the picture* more or less cyan (FR-LAB-05); turning it round turns its keys' hints round. A line gives Shift's multiplier and says the frames keep their look either way. The palette's commands for them use the same words. A change to the preset or a sign, here or from the palette, says what `+D` is now and where to change it back ("Numpad keys: Num 7 is +D · Letters again in Preferences"), since it changes every correction key at once.
- STEP SIZES: D, colour, K and S, and Shift's multiplier (FR-LAB-04).
- ROLLS: the scan setups, how many there are, and *Scan setups…*, which opens their library over Preferences (FR-LENS-02); whether the analysis skips blank frames (FR-LAB-19); and whether corners placed by hand make the frame the frame reference as they're applied (FR-GEO-11).
- UPDATES: update checks, off unless turned on (NFR-DIST-02).

A note that explains a setting reads below its control, in plain text; the self-test's result is a readout, in mono, and keys are keycaps.

The surround isn't here: `B` cycles it in Review and in Edit, each its own, for the session (FR-VIEW-06).

### 10.6 Export

The approved design is v7 (`docs/design/handoff`).

- **The settings,** in Edit's Export tab and behind the export dialog's Settings. A line at the top says that every export uses them. They come in three groups:
  - FILE: the format, compression or quality, colour space and size.
  - NAME: the template, with its tokens as chips and as a list that `{` opens, showing each token's value for the frame on show. Below it, the name it gives: `→ portra_400_aug_2026_07.tif`. An error says what and where.
  - DESTINATION: beside the RAW files or a folder, with the path that gives, and what happens to a file that exists.
- **The export dialog** (`Ctrl+E`; `Ctrl+Shift+E` for the frame on show):
  - the whole roll or this frame (`F`);
  - the frames that aren't accepted, and the skipped ones (FR-LAB-12);
  - the settings in one line, which `S` opens;
  - the destination and the first file names;
  - the offers.

  Each offer's button shows its key. When an export can't start, the dialog says why and offers the way on: fix the file name, choose a folder, or open a variant that hasn't been analysed. Its export keys do nothing then. From the library it exports the roll's pick, and from the roll page the variant selected (FR-VER-03).
- **The queue.** While exports run, the right end of the key-hint line shows `EXPORTING 12/36` with a bar, on every page. `Ctrl+J` opens the queue: each job's roll, scan and variant, its destination, settings, progress and outcome, with Cancel and Show in Finder (Show in folder on Windows and Linux). A finished job shows a toast saying what happened, and a frame that failed is listed with its reason. A toast for an export that ends while Halid is behind another window stays until the window is in front again; nothing outside the window signals it.
- **Review's bottom bar** shows `EXPORTING 12/36` over its export button while its roll is in the queue. Nothing is drawn on the frames.

## 11. Non-functional requirements

Performance targets are measured on an Apple M1-class machine or an equivalent x86 machine (8 cores, 16 GB), with 24 MP RAW files unless stated otherwise.

| ID | Requirement | Priority |
|---|---|---|
| NFR-KEY-01 | **Keyboard-first:** every P0 action can be done without a mouse. | P0 |
| NFR-PERF-01 | A correction keypress updates the frame in Edit in **< 50 ms** (p95), at tile resolution (§9.4). The full-detail render follows within NFR-PERF-02. | P0 |
| NFR-PERF-02 | A change in Edit (the detail view) shows at full detail in **< 100 ms** (p95). | P0 |
| NFR-PERF-03 | Moving to the next strip shows converted frames in **< 100 ms** (prefetched). | P0 |
| NFR-PERF-04 | Embedded thumbnails for a 36-frame roll appear in **< 1 s**. Import and roll-wide auto correction finish in **< 10 s**. | P0 |
| NFR-PERF-05 | A full-resolution 24 MP export takes **< 2 s** per frame. | P0 |
| NFR-PERF-06 | An experienced user fully corrects and accepts a 36-frame roll in Lab mode in **< 5 min**. This is a usability target. | P1 |
| NFR-PERF-07 | In GPU preview mode, a correction keypress updates the frame in Edit in **< 20 ms** (p95), about one display frame. | P1 |
| NFR-PERF-08 | A library of 500 rolls opens in **< 1 s** and scrolls at 60 fps in both layouts, using virtualized lists and cached thumbnails. | P1 |
| NFR-MEM-01 | Handles RAW files of 60 MP and more, with peak memory **< 3 GB** during import and export. Their concurrency is limited by memory. | P0 |
| NFR-QUAL-01 | f32 throughout. 16-bit output shows no banding or posterization, and 8-bit output is dithered. | P0 |
| NFR-PLAT-01 | Runs on macOS 13+ as a universal binary, Windows 10+ (WebView2), and Linux as AppImage and .deb (WebKitGTK). | P0 |
| NFR-PLAT-02 | **An app, not a web page,** in every webview: a drag, a double- or triple-click or Select All selects no text, the cursor stays an arrow over text, and images don't drag. A double-click that opens a page ends there: its second click doesn't act on what the new page puts under the pointer. Text fields keep their caret and selection. What a user may want to copy can be selected: a path shown in full (an offline or unreadable scan's folder, the folder being imported, removed or relinked) and the error on the failure page. With text selected, Copy copies it, in Review and Edit too, rather than the frame's settings (FR-ROLL-01). A right-click (or the Menu key) opens none of the webview's own menu (Reload, Back, Inspect Element), except in a text field and over that copyable text, where its Cut, Copy and Paste are wanted. | P1 |
| NFR-DIST-01 | From the first public release (M4), the macOS app and dmg are signed with the project's own self-signed certificate, the same for every release (`ui/scripts/signing-identity.sh`), so macOS keeps what it allowed the app across updates. They aren't notarized: there's no Apple Developer account (decided 2026-10-27). A dmg downloaded in a browser makes macOS ask once (System Settings → Privacy & Security → Open Anyway); `install.sh` downloads with curl, checks the app's checksum and that it's signed with that certificate (its pinned designated requirement), and installs it without the question. The Windows installer isn't signed in the beta (decided 2026-10-28): SmartScreen warns, and *More info → Run anyway* opens it. It's signed through the SignPath Foundation once the project is approved ([#118](https://github.com/halid-app/halid/issues/118)), which the beta doesn't wait for. Builds before that are internal (§14.1, "Signing"). | P0 |
| NFR-DIST-02 | Auto-update through the Tauri updater, opt-in: off, the app makes no requests (NFR-PRIV-01). The first start's welcome asks, with neither answer picked; no answer leaves it off, and yes looks once the welcome closes. On, it looks at launch and every hour while open, asking at most once a day. A release it finds is downloaded quietly, then a toast says it's ready, with *Later*, *What's new* (the new version and its notes: the releases after the running one) and *Install and restart*. The toast stays until the person answers it, and takes no key meant for their work. It installs only when told to, never during an export. Updates are signed with the updater's own key, and one with a bad signature is refused.<br>• Help's *Check for updates…* looks now, on or off, and shows what it finds in a dialog with the same notes.<br>• **What's new:** the app carries its changelog. The first start after an update shows the releases since the version that ran before, once, whether updates are on or not; Help's *What's new* shows every release. The version that ran last is kept in the preferences (`lastVersion`); a first start records it and shows the welcome instead. A link in the notes opens its page on Halid's GitHub when clicked; a link elsewhere shows as text, and images and HTML aren't shown, so the notes make no request.<br>• Installing installs the new version, then saves everything and starts the app again. A release downloaded already isn't downloaded again. An install that fails leaves the app working as it was, and an export started while the update downloads holds it back.<br>• The manifest is the latest release's `latest.json`, with each kind of install's own update: the AppImage's, and the .deb's, which installs with the system's admin prompt. The time of the last check is kept in the data directory (`updates.json`).<br>• A build without the updater's public key, as one from source, never looks. | P1 |
| NFR-DIST-03 | *Retired 2026-11-24.* A Homebrew tap with the command line tool as a formula. Halid ships no command line tool, and `install.sh` installs the app. | — |
| NFR-DIST-04 | **Nix:** the repository is a flake (`flake.nix`, `nix/package.nix`) that builds the app from source for x86-64 Linux, the UI included, against the nixpkgs its `flake.lock` pins, and installs it with its desktop entry and icons. It's built without the updater's public key, so it never looks for updates (NFR-DIST-02): Nix updates it. | P2 |
| NFR-PRIV-01 | Fully offline: no network access and no telemetry. Update checks are opt-in only. | P0 |
| NFR-REL-01 | No data loss on a crash or power cut: autosave with atomic writes (FR-DATA-03). | P0 |
| NFR-REL-02 | **No data loss from a file the app can't read.** Saved state written by a newer version of the app, or damaged, is never overwritten, on import, relink or load. A damaged file comes back from its `.bak` (FR-DATA-03), with a notice; with no usable `.bak`, the scan says why it can't open and is left as it is, until the user starts it over, which keeps the damaged files. | P0 |
| NFR-REL-03 | **One failure doesn't take the app down.** A frame that can't be read, rendered or analysed shows why, and the rest go on. A panic in the engine or an export worker is caught: what was saved stays saved, and the export job fails that frame with its reason. Errors reach the UI as types, and the UI words them. When the app can't go on (the engine stopped or couldn't start, or the UI hit an error it can't draw past), a page takes the window: what happened, that saved work is safe, what to do, and where the log is. When the engine stopped with an export running, it also says how far the export had got, that it goes on until Halid quits, which stops it, that the frames written are whole and where, and how to write the rest ("If a file exists: Skip"); exports waiting won't start. Its buttons show their keys: *Reload* (`Enter`), only after an error drawing a page, which draws the window again from the library; *Quit*; *Copy diagnostics* (`C`), which says on the page that it copied; and *Report a problem…* (`R`). Nothing acts on the page under it: of the keys and menus, only those four work there, and Quit doesn't ask first, stopping any export. | P0 |
| NFR-ACC-01 | Visible keyboard focus, text-based states and readouts (never color alone), UI scaling from 100% to 200%, and a high-contrast theme (Auto follows the system's contrast setting). Every page fits a 1366×768 screen at 100%, and a 1920×1080 one at 200%; Edit's 100% stays one image pixel per screen pixel at every scale. | P0 |

## 12. Testing and validation

### Unit tests (halid-core)

- The math of each stage: flat-field division, base normalization, density, levels, the print curve, and the output transfer functions.
- **Step-correction invariants:**
  - `+D` lowers mean luminance. A step moves mid-grey on the print by its size in print density: a D step in every channel alike, a C, M or Y step in its own, whatever the channels' levels.
  - `+C` lowers red relative to green and blue, and the same holds for M/green and Y/blue.
  - `+K` scales the print's slope at mid-grey by its factor and leaves mid-grey where it is.
  - `+S` raises chroma at mid-grey, and S at −40 gives greyscale.
  - Steps add up and undo each other: `+n` then `−n` gives back the original output, bit for bit.
  - Auto levels are unchanged by any combination of steps (FR-LVL-06).
- **Auto neutral** (FR-LVL-07): the fit finds a known axis off the line the percentiles join, from their axis and from out of its reach; keeps to the greys of a roll mostly of one colour, and of a frame mostly sky with the roll's axis to start from; leaves a roll with no greys, or greys at too few tones, to its percentiles, and puts a night roll's greys back on its stock's axis; asks with the axis of the library's rolls of the same stock and setup, keeps the copy taken over the library's, and records a roll's own for the others; moves with a base error; weighs each frame the same; leaves an outlier frame out (FR-LVL-01); and takes the same pixels from a frame however it is turned or flipped. B&W keeps its percentiles.
  - The sign conventions (FR-LAB-05) flip what a key does and how a step reads, and never a render.
  - On B&W, C/M/Y and S steps don't change the output.

### Synthetic tests

- **Vignetting:** apply a known radial falloff to a flat synthetic negative. After flat-field correction, the corner-to-center density difference must be under 0.01.
- **Distortion:** apply a known k1 to a synthetic frame border. Auto-estimation (FR-LENS-06) must recover it to within 5%. It waits for FR-LENS-06 (P2).
- **Roll-wide stability:** a roll of similar frames plus one extreme outlier, such as a night shot. The roll levels must move less than a set threshold when the outlier is added or skipped.

### Golden images (halid-cli)

- **Synthetic cases:** `halid golden check --synthetic` makes negatives with known densities, vignetting and a matching flat-field (C-41 on Bayer and X-Trans, and B&W), converts them through the app's engine, as the app exports them, and compares each output with a positive computed from §8's formulas, with a ΔE2000 limit (mean ≤ 1.0, max ≤ 3.0). They run in `cargo test`, and every case reports, not only the first that fails.
- **Real negatives,** stored in Git LFS: C-41 and B&W, several cameras including X-Trans, and a **ColorChecker shot on film**, converted at fixed settings and compared with outputs reviewed by eye, with the same limits. None are in the repository yet (`tests/golden/README.md`).
- ColorChecker neutrals are checked for neutrality after auto neutral (FR-LVL-07), once a ColorChecker shot on film is among the fixtures.
- **Frame detection:** `halid golden detect` runs the analysis's detection path, every frame placed in its roll's setup, on the rolls a manifest lists, against corners a person checked: the frames whose crop is right on its contact sheet, blessed as found, and corners placed by hand in the app on a copy of the roll. It counts the frames detection is sure of, right and wrong, and those it is unsure of (FR-GEO-01), with their corners' error and the spread of their base samples. A frame sure and wrong fails it. The synthetic capture rolls run through it in `cargo test`; real rolls stay out of the repository (`tests/golden/README.md`).

### Export files

- Each colour space, format and film type: a synthetic frame is written, read back, decoded through its own embedded profile with Little CMS, and compared in Lab with the working-space render. 16-bit TIFF: ΔE2000 max ≤ 0.5. 8-bit JPEG at quality 100, on flat patches: mean ≤ 1.0.

### End-to-end tests

- **Keyboard end-to-end test:** WebdriverIO drives the Tauri app on a 36-frame fixture roll (`halid golden synth --frames 36`, with its flat-field) using **only key events**. It corrects frames, carries steps over (`=` and `Ctrl+Shift+Enter`), skips, accepts a frame and a strip, undoes and redoes, and opens the export dialog to check its counts. Then it checks the saved variant file (`variants/<id>.json`) against the expected states and steps. The roll is imported through the engine's own `import_scan`, because WebDriver can't drive the native folder picker. The import's own steps get their folder as a drop on the window: the setup step shows the flat-field the engine found in it, as the picture the engine made of it (`e2e-app/import-setup.e2e.ts`). The synthetic RAW files embed a preview, as a camera's do, so the folder step's thumbnails and a frame's embedded preview are loaded in the webview, from a folder whose path the URL has to encode (`e2e-app/import.e2e.ts`). Its export (`e2e-app/export.e2e.ts`) exports the accepted frames and checks the files: their names, their number, 16-bit TIFF with the profile, no skipped frames, and a second export keeping both. A cancel partway leaves no temporary file, quitting while it exports asks first (on macOS from outside the app too, as the Dock asks it to quit), and a finished export offers its folder.
- **Persistence:** kill the app in the middle of a session, with one edit made after the last autosave, then relaunch it and check that the state matches the last autosave, and that the roll reopens where the cursor was. Then relaunch it on a `preferences.json` from a newer version: the window says which file and what to do, and the file is left as it was (`e2e-app/start.e2e.ts`).
- **Updates** (NFR-DIST-02, macOS): an older test build looks on a local server, with throwaway keys. Off, it makes no request; Help's *Check for updates…* finds the newer build; its update signed with another key, or changed after it was signed, is refused and the old app goes on; signed, it's installed and the app starts again as the newer version (`e2e-app/update.e2e.ts`).
- **Latency:** the keyboard test also times a keypress to the frame on screen at its new revision (its tile, or its own size where that's on show), against a threshold sized for CI's runners (750 ms p95). NFR-PERF-01's own measurements are in `docs/performance.md`.
- **The driver:** WebdriverIO with `@wdio/tauri-service`. On macOS and Linux it uses the WebDriver server embedded in the app (`tauri-plugin-wdio-webdriver`), since macOS's WKWebView has no driver of its own. On Windows it uses WebView2's own driver (`msedgedriver`, through `tauri-driver`).
  - It sends key events from JavaScript, with `code` and the modifiers, so they take the whole path: the dispatcher, the key map, Rust and the files. The one thing they skip is the native menu's handling of Cmd shortcuts, which the menu test covers.
  - The embedded server (not on Windows), and a command that gives the tests the app's process to kill, are in the app's `e2e` feature, which only test builds enable (`pnpm run app:build:e2e`). CI checks that release builds don't depend on them.
  - The tests kill the app as a crash or a power cut would, from outside: a crash of the app's own would leave a crash report, and macOS's dialog would offer to reopen it. A test build starts only on a library of its own (`HALID_DIR`), so one started by hand, or reopened, never opens the user's.
- Playwright stays for the browser build on the mock: its keyboard tests, in Chrome and WebKit (the engines of Windows' WebView2 and of the Mac and Linux webviews), and the prototype comparison.
- Waits are for conditions, not fixed times. Where a test must wait a fixed time, one factor shared by the specs stretches it on slow runners (CI's software WebGL), and latency checks keep their own thresholds.

### GPU preview parity

- Render each fixture tile in GPU mode, read it back with `readPixels`, and compare it with a lossless CPU render of the same state. The CPU render comes from a debug command, not the JPEG preview: the `e2e` build's `e2e_parity` takes the read-back pixels and returns the ΔE2000 mean and max. Limits: ΔE2000 mean ≤ 0.5 and max ≤ 2.0.
- Run the check at step 0 and at extreme steps (D, C, M, Y and S at ±40, K at ±10), and on a B&W variant's frames at D, S and K.
- The test runs in the end-to-end suite. CI machines without a GPU use a software WebGL renderer, which checks correctness only, not performance.
- The startup self-test (§9.4) uses the same comparison on one small patch.

### Performance and CI

- `criterion` benchmarks for tile render (NFR-PERF-01), detail render, import and export. CI runs them on pushes to main, which become the baseline, and on pull requests that change them, and reports each against main's last run. It doesn't fail on a regression: on a shared runner, running the same code twice moved one benchmark by 15% (`docs/performance.md`). A gate waits for a dedicated runner, or for a regression confirmed by a second run.
- CI matrix: on every pull request and push to main, Ubuntu runs clippy, the Rust tests (with the synthetic golden cases), the contract check, a check that the workspace builds with Rust 1.90 (its `rust-version`), the UI's checks and Playwright, and the real-app tests under Xvfb; Windows x64 runs the contract check and the UI's checks; the Rust tests run on macOS (arm64 and x64) and Windows x64; and the real-app tests run on macOS too. Windows' real-app tests join once their driver opens a session ([#65](https://github.com/halid-app/halid/issues/65)).
- Release builds (`.github/workflows/release.yml`, when Knope's release pull request merges, and by hand): the macOS universal .app and .dmg, the Windows NSIS installer and the Linux AppImage and .deb. Each is checked (both slices and `minos` 13.0 on macOS, and its signature as the app, so macOS remembers the folders it was allowed: Halid's own certificate when it's a secret, meeting the requirement `install.sh` pins, else ad hoc; the licence files; WebKitGTK 4.1 in the .deb's dependencies), and its app is started on a scratch library (`ui/scripts/smoke.mjs`). The bundles and their SHA-256 sums go to a GitHub Release: from the release pull request, published as the latest release once the repository is public, which `install.sh` and the updater read (not a pre-release, which they'd pass over); a draft while it's private, and for a build by hand.
- Releases with [Knope](https://knope.tech) (`knope.toml`). A pull request that changes something users notice adds a change file in `.changeset/`, and a CI check (`changelog.yml`) asks for one unless the PR has the `no changelog` label, which its author adds and the maintainer checks in review. On every merge to main, `prepare-release.yml` updates the release pull request (the first is 0.1.0, the version the files carry; Knope raises it after that): the next version in every file that has it (the workspace's `Cargo.toml` and `Cargo.lock`, `ui/package.json` and its lock), and its section of CHANGELOG.md, the change files gathered and deleted. Merging it builds the release, tagged `v<version>`, whose notes are that section (`ui/scripts/changelog-section.mjs`). The update's notes are the latest ten releases, which the app narrows to the ones after the version it runs, and the app bundles CHANGELOG.md for its *What's new*.

## 13. Milestones

Done, each with its issues and pull requests on GitHub:

- **[M0: Pipeline](https://github.com/halid-app/halid/milestone/1)** (2026-09-30): the pipeline (§8) and the `halid` command line tool.
- **[M1: Lab mode](https://github.com/halid-app/halid/milestone/2)** (2026-10-02): the app, with Review and Edit (§5.1), the two key presets, accept, skip, carry-over, undo and autosave.
- **[M2: Library, detail and lens](https://github.com/halid-app/halid/milestone/3)** (2026-10-07): the library, the roll page, scans and variants, Edit's sidebar, frame detection, crop and rotate, the scan setups, zoom and GPU previews.
- **[M3: Export and packaging](https://github.com/halid-app/halid/milestone/4)** (2026-10-20): export, with its settings, dialog and queue, colour spaces and ICC, and release builds for all three platforms.

Under way:

| Milestone | Scope | Exit criteria |
|---|---|---|
| **M4: Public beta** | Without a design pass, on the existing design system:<br>• remapping (FR-KEY-06), the shortcut overlay by context and a palette of every command (FR-KEY-03, -09);<br>• onboarding with the flat-field guide, Help and About, and diagnostics (§6.13);<br>• accessibility: a high-contrast theme and UI scaling (NFR-ACC-01).<br><br>Data safety (NFR-REL-02, FR-DATA-07), the rename to Halid, and a review of the whole code base, failures (NFR-REL-03) and the import's memory (NFR-MEM-01) included.<br><br>The P1s chosen for it: blank frames (FR-LAB-19), camera and lens suggestions (FR-LIB-06), selection and sync (FR-ROLL-03, FR-GEO-08), recipes (FR-ADJ-06), export presets and metadata (FR-EXP-07, -08), and opt-in updates (NFR-DIST-02).<br><br>Docs. The first public release: the repository made public, signed macOS builds and an install script, with Windows unsigned until SignPath approves (NFR-DIST-01). | All P0s are done and there are no open P0 bugs. The public release meets NFR-DIST-01. |

## 14. Open questions

### 14.1 Decided

| Topic | Decision |
|---|---|
| Step sizes | **Measured on the print, at mid-grey** (§5.2, §8): one D step is 0.05 print density (⅙ stop), and one C/M/Y step 0.02 (CC2), on every roll and in every channel. M0 found that a step in the negative's density looked like 0.4 to 0.7 stop, and differently on each roll; testing M2 on a real roll, 0.005 of negative density felt right for colour, which is CC2 on the print. |
| Sign convention | **Print density:** `+D` darkens and `−D` lightens; `+C` adds cyan, and M and Y work the same way (§5.2). The invert toggles (FR-LAB-05) stay for people coming from labs with the opposite convention. They turn the keys and readouts round; steps are stored in print density. |
| Outlier frames | **Left out of the roll's levels** (FR-LVL-01), with no setting. Plain pooling failed the §12 stability test: one overexposed snow frame moved the roll's levels by about 12%. A frame that sits outward of the roll's median black or white point, by more than 3 robust standard deviations and by at least one D step (0.05), is left out of that end's pool. This takes rolls of 5 frames or more; smaller rolls are pooled plainly. That brought the shift down to about 0.01% (`docs/m0-notes.md`, conflict 1). The constants were set on one roll, and are tuned on more with the print curve (§8, stage 8). |
| Auto neutral | **A straight neutral axis per roll** (FR-LVL-07), fitted to its pixels; no setting, and pick neutral (FR-LAB-18) the override (2026-11). Measured on four rolls (CineStill 400D, Portra 400, Ektar 100, Portra 160), the axis found by down-weighting colourful pixels is straight to within 0.011 to 0.015 `N` across the printable range; the bend seen at first came from the bands' plain medians, which sky, water and neon pull. A curve fitted per roll followed them, so the film's toe, below `N` 0.06 where the print is near black, is left. A per-stock curve, from many rolls of each stock, would be the place for it. A roll whose own axis is unclear takes its stock's on its setup (2026-12): the median of the clear axes of the library's other rolls of both. On nine rolls of one camera, blue's slope against green was 1.07 to 1.36 and red's 0.71 to 0.93, so a fixed axis for every stock and camera was not taken. The constants (16 bands, a reach of 0.08 density and a trust of 0.24, 16 passes, the clear axis's thresholds) were set on those four rolls and the synthetic ones, and are tuned on more. |
| Auto-exposed rolls | **Each frame's base follows its EXIF exposure** (FR-CONV-02), not its own rebate (2026-11). On two rolls scanned in auto-exposure, Fomapan 400 (32 frames) and Ektar 100 (37), the rebate's samples spread 0.19 and 0.12 in log density; brought to one exposure by their EXIF, 0.06 and 0.03. A rebate sample can't do better alone: on rolls scanned at one exposure they keep within 0.002 to 0.007, but one Fomapan frame detection was sure of sampled 0.28 brighter than its EXIF says, and on the Ektar roll, scanned without a flat-field, frames at one shutter speed sampled up to 0.08 apart. EXIF's nominal settings cost about 0.03, a tenth of a stop, so the notice at import stays (FR-IMP-10). With it, each frame comes out as the film was exposed: the camera gives a dense negative more light (each frame's density above its own rebate follows its scan exposure, r = 0.91 and 0.68), and the render's tone now follows that density, r = 0.87 and 0.88, where the one base gave −0.31 and 0.32. Ektar's colour stopped following the scan exposure (R−G r = −0.14 and B−G 0.19, from −0.63 and 0.64). |
| What K means | **Contrast about mid-grey** (§5.2, §8): K scales the print curve's slope at mid-grey and leaves mid-grey where it is. Before, it scaled the slope at the logistic's midpoint `N₀` and kept the curve's ends. With the tuned `N₀` = 0.1, near the black end, it mostly moved mid-grey: K+10 lifted it from 18% to 52% reflectance. |
| Signing | **From the first public release (M4), not M3** (NFR-DIST-01). M3's builds are internal drafts, so they stay unsigned. On macOS, the project's own self-signed certificate, without notarization: there's no Apple Developer account (2026-10-27), so a browser download asks once, and `install.sh` installs without asking. On Windows, the SignPath Foundation's free signing for the open-source build, which needs the repo public and the project approved ([#118](https://github.com/halid-app/halid/issues/118)); the beta doesn't wait for it, so its installer ships unsigned (2026-10-28). Private lab builds need their own certificates. Homebrew doesn't replace signing: Homebrew 5.0 stopped helping apps past Gatekeeper, and casks that aren't notarized leave Homebrew's own tap in September 2026. Halid has no tap either (2026-11-24): its one formula would have been a command line tool, and Halid ships none. |
| Frontend framework | **React**, with TypeScript and Vite (§9.1). |
| GPU previews | **Available as an option:** a *Preview rendering* setting of Auto, GPU or CPU, using WebGL2 in the webview. Export stays on the CPU (FR-VIEW-05, §9.4). |
| Lensfun | **Acceptable.** The chosen route is to read the lensfun database directly in Rust instead of linking the LGPL C library, which avoids building a C dependency on three platforms. Linking the library stays as the fallback (FR-LENS-07, §9.7). |
| Flat-field at import | **Recommended, not required** (FR-IMP-06). |
| EXIF/XMP content | **EXIF describes the scanning camera,** and its date is the scan time (2026-10-28). Film camera, film lens, stock and shooting dates go in XMP (FR-EXP-07). Both are written without a crate of their own (§9.7). |
| License | **Open source, dual-licensed MIT OR Apache-2.0**, the Rust ecosystem norm. It is compatible with the LGPL dependencies, and with shipping the CC BY-SA lens database as a separate data file. The LGPL dependencies are rawler (LGPL-2.1, statically linked, so binaries fall under its relinking terms, which publishing the source satisfies), LibRaw if it's adopted, and lensfun. Release builds are published only while the repository is public, so the source comes with them; while it's private they stay internal drafts (`release.yml` checks the visibility). The bundles carry LICENSE-MIT, LICENSE-APACHE and THIRD-PARTY-NOTICES.md, which `ui/scripts/notices.mjs` writes at bundle time from every crate the app links and every npm package the UI ships. |
| RAW coverage | **rawler is the primary decoder.** It covers every FR-IMP-02 format, CR3 and X-Trans RAF included, with three gaps: Nikon HE/HE★, Sony ARW compression 32766, and cameras missing from its database. A fallback for those is planned, not built: LibRaw (untested on these gaps); until then, converting to DNG gets round them (`docs/raw-coverage.md`, §9.7). Testers' reports go to [#153](https://github.com/halid-app/halid/issues/153). |
| Library storage | **Files stay in place.** The library points to scan folders and never moves, copies or deletes RAW files (FR-LIB-02). |
| Versions | **Re-scans and edit variants:** Roll → Scan → Variant, with one pick per roll (§6.12, §9.6). |
| Export settings | **The user's, not a roll's:** one set with the preferences, used by every export (§6.9). Presets are named copies of them to choose from (FR-EXP-08). |
| File names | **Lowercase, with underscores:** no spaces, capitals or dashes, whatever the template or the roll's name holds (FR-EXP-04). |
| B&W export | **Greyscale files,** with a grey profile (FR-EXP-01, -02). |
| Visual direction | **Minimal black and monochrome with an orange accent,** and no orange touching the photos (§10). The design is done in Claude Design (`docs/design/claude-design-prompt.md`). |
| Roadmap after v1 | Tracked as issues: TIFF/flatbed input [#1](https://github.com/halid-app/halid/issues/1), E-6 [#2](https://github.com/halid-app/halid/issues/2), ECN-2 [#3](https://github.com/halid-app/halid/issues/3). The order hasn't been decided. Each has a design step to take first: an input layer before TIFF input ([#148](https://github.com/halid-app/halid/issues/148)), and a conversion model per process before E-6 ([#147](https://github.com/halid-app/halid/issues/147)). |
| Name | **Halid** (decided 2026-10-19), replacing the working title film-converter. The code, the app and the files it writes are renamed, reading the old names they find. |
| Scan settings | **In a hidden `.halid/` folder beside the RAW files** (decided 2026-10-20, FR-DATA-02), not in a visible one and not in the app's library: they travel with the folder, and the library can be rebuilt from them (FR-LIB-12). |
| Going public | **At the first public release,** the end of M4 (decided 2026-10-20). Before that, the AI co-author lines were taken out of the history. |
| Sharpening | **None, in the preview or the export** (decided 2026-11-06, [#319](https://github.com/halid-app/halid/issues/319)). A view shows an ideal downscale of the export's pixels (§9.4); a camera scan looks softer than a lab scanner's, which sharpens its output, and sharpening is left to the app that edits the file next. |

### 14.2 Still open

Nothing at the moment.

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
| **Step** | One unit of a Lab-mode correction (D, C, M, Y, K or S). Step 0 is the auto result. |
| **S** | The saturation step: how intense the positive's colours are. −40 is greyscale. |
| **Capture** | The whole camera image of a frame: the frame, and around it the rebate, sprocket holes and film holder. |
| **Roll** | One physical roll of film, with its metadata: stock, format, shot dates, camera, lens, notes. |
| **Scan** | One scanning session of a roll: a folder of RAW files with a scan date. A roll can have several. |
| **Variant** | One set of corrections on a scan, like a virtual copy. A scan can have several. |
| **Pick** | The scan and variant that represent a roll in the library, and the default for export. |
| **Recipe** | A named, standing offset of the Lab steps, carried from roll to roll; a variant keeps a copy. Step 0 includes it (FR-ADJ-06). |
| **Selection** | The frames an accept, a skip, a paste, a sync or an export acts on: the active frame, or several selected with `Shift` and the arrows (FR-ROLL-03). |
| **Token** | A placeholder in a file name template, in braces, such as `{roll}` or `{frame:02}`. Each frame's own value replaces it when the frame is exported (FR-EXP-04). |
| **Export job** | One export in the queue: its frames, their names and the settings, taken when Export is pressed (FR-EXP-05). |
| **Strip** | A run of frames as the negatives are cut for a sleeve: 6 for 35mm, 3 for 6×6 (§5.1). |
| **Filmstrip** | Edit's row of the roll's frames under the picture, as one length of film (FR-LAB-01). |
| **Sleeve** | An archival binder page that holds a roll's strips in rows. The library's sleeves layout mimics it. |
| **Edge print** | The numbers and text printed along the film's edge (frame numbers, the stock). The app echoes it in muted orange. |
| **Surround** | The background behind the photos. It affects how light and contrasty they look (FR-VIEW-06). |
