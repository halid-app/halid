# Handoff: film-converter desktop UI

## Overview
Desktop UI for film-converter. The app turns RAW camera "scans" of negatives into finished photos and keeps an archive of every roll. It is built to feel like a lab scanner: every frame is auto-corrected, the user nudges density and colour in fixed steps from the keyboard, accepts, and moves on. It covers SPEC.md §5, §6.11, §6.12, §7 and §10.

The app is dark only and keyboard first, and everything also works with a mouse. Target windows are 1280×800 to 2560×1440. It will be a React app inside a desktop web view.

## About the design files
The files in this bundle are **design references built in HTML**. They are prototypes that show the intended look and behaviour, not production code to copy. Rebuild them in the app's React codebase using its own patterns. If no UI layer exists yet, set one up; the SPEC's React + web-view stack is the natural choice.

- `Film Converter v3.dc.html` is **the final prototype**. Open it in a browser. A "SCREENS" tab on the left edge jumps to every state.
- `Design System.dc.html` is the token and component reference sheet. Some specimens predate v3.
- `design-tokens.json` holds the colour, type, spacing, radius, size and film-format tokens to sync into code.
- `support.js` is the runtime the `.dc.html` files need in order to open. It is not part of the design.

Every component carries a `data-component="…"` attribute in the prototype's DOM. Use those names for the React components.

## Fidelity
**High fidelity.** The colours, type, spacing and interactions are final. Rebuild them exactly. Image corrections are faked with CSS filters: D is brightness, C/M/Y a multiply tint, K contrast. The real pipeline replaces them. The photos are picsum.photos placeholders.

## Hard visual rules
1. The screen is monochrome near-black. The only colour is the photos and one accent: orange `oklch(0.74 0.16 58)`.
2. Orange is only for keyboard focus, the active-frame marker, primary actions, and values that differ from their default.
3. **Orange never touches a photo.** No orange border, glow or fill around or behind a frame. The active frame gets a 1px `#d9d9d6` outline 3px out, plus orange marks in the edge print below the frame.
4. States are always written as text: `AUTO`, `CORRECTED`, `ACCEPTED`, `SKIPPED`. Never colour alone.
5. All numbers use `IBM Plex Mono` with tabular figures.
6. Histograms are neutral grey. Channels are separated by position (R/G/B), never by hue.
7. Edit shows the frame directly on the surround colour: black `#000`, dark `#262626` or mid `#767676`. Review and Edit each keep their own surround setting.

## Screens

### 1. Library: strips view (`LibraryRollRow`, `FilmStrip`, `FilterBar`, `DayHeading`)
- **Top bar (48px):** "LIBRARY" label, Strips/Sleeves segmented switch, Sort select (shot date, scan date, stock, name), search (`/` to focus), roll/frame count, and an orange **Import** button.
- **Filter bar (40px):** Process (All/C-41/B&W), Format (All/35mm/120), Status (All/In progress/Done/Offline), Camera select, Year select. Active filters show in orange with a count and Clear. If nothing matches: "No rolls match" and a clear button.
- **Rolls:** newest first. When sorting by shot date, rolls shot on the same day sit under a day heading ("3 JUL 2026 · 2 ROLLS"). Rolls shot on the same day sort by `seq`.
- **Row header:** ▸ selection marker (orange), name (14/600), metadata (stock · format · date · camera only when same-day cameras differ · scans), the first line of the notes (italic, `#72726f`, cut off), and "n/N accepted". Offline rolls show an `OFFLINE` badge and "Locate…".
- **Strip:** scrolls sideways on a `#050505` base. 35mm has perforation bands top and bottom, 8 perforations per frame (13px bands, `#2b2b2b` 42% duty). 120 has a plain edge. Edge print in `oklch(0.60 0.09 60)`, mono 9–10px ("12 … 12A").
- **Bottom:** a clickable key-hint line.

### 2. Library: sleeve view (`SleevePage`)
- Pages flow in a grid (`minmax(340px,1fr)`). **Every page has a fixed 1.2 aspect ratio**, and the film is centred inside it so rows line up across formats. Rows hold 6 frames for 35mm, 12 for half-frame, 4 for 6×4.5, 3 for 6×6/6×7 and 2 for 6×9.
- The label shows the name, a same-day counter ("1/2") and the accepted count. The selected page gets a `#6a6a68` border.
- The full-size sleeve (`Space` or click) is an overlay with a two-line header (name and metadata), "Edit roll E", an orange "Open scanning ↵", and a key-hint line underneath. It is sized from the window height so it always fits.

### 3. Roll page (`RollMetadataForm`, `StockPicker`, `DateRangeField`, `DatePicker`, `ScanList`)
- **Left: metadata form**, in a 96px label column:
  - Name, the first field.
  - Film stock: type-ahead catalogue of "Kodak Portra 400 · C-41 · ISO 400". E-6 stocks show "NOT SUPPORTED YET". "+ Add custom stock".
  - Format (segmented).
  - Shot date: start–end fields, a Single day/Range switch, and Clear.
  - Roll on day (seq), Camera, Lens and Notes.
  - "Remove from library…" with the note "Files on disk are never deleted."
- **Right: scans.** Each scan card shows its name, date, setup, a `FLAT-FIELD` or `NO FLAT-FIELD` badge and the frame count. Variant rows show the ▸ selection marker, the name, a `PICK` badge (light fill), a progress bar and the accepted count. Actions: Open, New scan…, New variant, Set as pick P, Delete variant… ⌫.
- **Below:** the pick's film strip.
- **Key-hint line:** changes with context. "SCANS" mode shows `j k ↵ P i Ctrl D Ctrl I Ctrl E Esc`; "EDITING" mode shows `Tab ⇧Tab ↑↓ ↵ Esc`.

**Date picker.** A 268px popover under the field.
- Month header with ‹ ›, a "PICK START DATE / PICK END DATE · FROM …" line, and a Monday-first 7×6 grid.
- Selected ends are filled `#d9d9d6` with `#0b0b0b` text. Days in the range are `#262626`. Today is underlined, future days are dimmed, and the keyboard cursor has a 1px orange outline.
- Keys: arrows move by day and week, PgUp/PgDn by month, ↵ picks, Esc closes, Tab moves on.
- Picking the start moves focus to the end field. An end date before the start swaps the two, and a start after the current end clears the end.
- The date format is "12 Aug 2026". Typing a date is still allowed.

**Delete variant.**
- A dialog confirms. The corrections and states are removed; RAW files, other variants and exports stay.
- If the deleted variant was the pick, the pick moves to its neighbour and the dialog names it.
- A scan's last variant can't be deleted. Ctrl Z restores it.

### 4. Import (`Stepper`, `Notice`)
- **Layout:** a 240px step rail on the left (Folder → Roll → Metadata → Scan setup → Import).
- **Folder:** folder path plus a summary: file count, capture window, detected flat-field, frame count.
- **Roll:** "New roll" or "Add as a new scan of an existing roll", with a roll picker for the second.
- **Metadata:** the same fields as the roll page. The scan date is prefilled from capture time. If the shot date matches an existing roll, a "SAME DAY" notice gives the auto-suffixed name ("HP5 · 3 Jul 2026 · 2").
- **Scan setup:** setup text, and flat-field radios (detected file / choose another / none). "None" shows a non-blocking NOTICE.
- **Import:** progress bar, and thumbnails that fill a 6-column grid as they arrive.
- **Keys:** `j k` choose options, ⌫ goes back a step, ↵ continues.

### 5. Review (the scanning view; `ScanHeader`, `ReviewGrid`, `ReviewFocus`, `ReviewBar`)
- **Header (44px):**
  - ‹ back and the roll name.
  - Details that shorten first: stock | scan · variant | process | Levels.
  - `NO FLAT-FIELD` / `OFFLINE` badges.
  - Review/Edit switch, Overview/Strip/Single switch, Surround (Black/Dark/Mid), "n/N accepted", and a "?" button.
- **Three layouts (`V` cycles):**
  - **Overview:** every strip stacked, each one a film strip like the library's: `#050505` base, perforations on 35mm or a 10px plain edge on 120, 10px gaps between frames. The active strip scrolls into view.
    - **Edge print** under each frame, one line: `12` · the non-zero corrections (e.g. `D−2 C+2 Y−2 K+1`) · `12A`. The corrections are centred, mono 10px, orange, and cut off with "…" if the frame is narrow. Nothing shows between the numbers when all corrections are zero.
    - **Caption bar** below the film: a separate `#0b0b0b` bar 6px down, one line, 18px high. The state badge (text) sits on the left and the EV value (`+0.8 EV`, mono 10px) on the right. The EV is `#e6e6e3` when the frame is flagged (dark, bright or clipping) and `#72726f` when balanced. Tooltip: "Frame 12 · ACCEPTED · Looks bright · +0.8 EV".
  - **Strip:** 3 frames for 35mm or 2 for 120, as large as the window allows.
  - **Single:** one frame, as large as the window allows, at higher resolution.
  - In Strip and Single the caption bar shows state badge · non-zero corrections (they cut off first) · EV on the right; the tooltip also lists the corrections.
- **Active frame:** a 1px `#d9d9d6` outline 3px out, ▲ plus the number in orange with a 2px orange underline in the edge print, and a `#1a1a1a` caption cell.
- **Bottom bar (68px):**
  - Frame number and state badge.
  - `MiniHistogram`: 150×40, R/G/B side by side with clipping pips.
  - Exposure verdict ("Shadows clipping 3.4%" / "Looks dark · −0.9 EV" / "Balanced · +0.1 EV") with a hint ("Try −D (lighter) or −K"). Warnings are `#e6e6e3`; balanced is `#8f8f8c`.
  - Roll navigator: one tick per frame, grouped by strip, current strip outlined in orange, orange underline on the active frame. Tick height and fill show state: accepted full and light, corrected 60% grey, auto 28% dark, skipped a hollow outline. A legend with counts sits underneath.
  - Export button: outlined until every frame is accepted or skipped, then an orange "Export N".
- **Key-hint line:** every item is clickable, so it doubles as the toolbar. There are no separate Skip/Accept/Edit buttons.
- **Keys:** the correction keys don't edit here; they show a toast saying "press Z to edit".

### 6. Edit (the detail view, `Z`; `LightTable`, `EditDeck`, `DetailControls`)
- The frame sits as large as possible directly on the Edit surround.
- **Deck (214px), three columns:**
  - Left: tabs **Lab** Film Base Levels Tone Color Lens Crop Export (keys `1`–`9`). Lab shows the large D/C/M/Y/K readout (mono clamp(30–42px), non-zero values in orange, key caps under each). The other tabs show their controls, with a compact readout in the tab row. On B&W rolls C/M/Y are greyed out (`#333332`).
  - Middle: histogram with R/G/B side by side and clipping percentages.
  - Right: frame number and badge, strip info, **exposure readout** (`EV` label, value in mono 18px, verdict word such as "Looks bright"; white when flagged, grey when balanced, updates live with corrections, and the tooltip gives the hint), roll navigator, and Accept ↵ (orange), Prev =, Skip X, Auto ⌫.
- A clickable key-hint line runs underneath.

### 7. Overlays and states
- **Shortcut sheet (`?`):** keys grouped into Corrections · Edit, Accept & move, View, Go, Sleeve page, Everywhere, and Library · Roll · Import · Review.
- **Export dialog:** "NOT ACCEPTED" block listing CORRECTED and AUTO frame ranges, the skipped list, and the destination. Buttons: Cancel, "Export all N", and orange "Export N accepted". Keys: ↵ exports accepted, A exports all.
- **Command palette (`:` or Ctrl K):** 620px wide, 14vh from the top. Fuzzy search across all commands. With no query, it shows only commands relevant to the current page. Ctrl J/K or Ctrl N/P or arrows move, ↵ runs.
- **Offline roll:** cached thumbnails, a "DRIVE NOT CONNECTED" banner with the path, and Locate…. Editing and export are disabled.
- **Empty library:** a hint strip with dashed frames, "No rolls yet", and Import a roll….
- **B&W roll:** "B&W" in the header, C/M/Y inactive everywhere.
- **Remove from library:** a confirmation dialog stating that nothing on disk is deleted.
- **Toast:** `#181818`, 1px `#343434`, bottom centre, 2.4s.

## Exposure verdict (shared by the Review bar, captions and Edit)
- EV is the mean tone against middle grey, rounded to 0.1 and written with a sign (`+0.8`, `−1.2`, `±0.0`).
- Order of checks: shadows clip above 3% → "Shadows clipping x%" (hint "Try −D (lighter) or −K"). Highlights clip above 3% → "Highlights clipping x%" (hint "Try +D (darker) or −K"). EV below −0.7 → "Looks dark". EV above +0.7 → "Looks bright". Otherwise "Balanced".
- The Review bar shows a 150×40 mini histogram plus the verdict and hint for the active frame.

## Interactions and behaviour
- **Correction keys** match by position (`e.code`), so they work on any layout. Q/A D±, W/S C±, E/D M±, R/F Y±, T/G K±. Shift multiplies by 4. Limits are ±40 for D/C/M/Y and ±10 for K. `+D` is darker.
- **Accepting:**
  - ↵ accepts and moves to the next frame that isn't skipped.
  - **Space toggles accepted in place.** On a skipped frame it unskips to AUTO, or to CORRECTED if the frame has corrections.
  - ⇧↵ accepts the whole strip; Ctrl ⇧↵ applies the active frame's corrections to the remaining frames.
  - X skips or unskips, = copies the previous frame, ⌫ resets to auto.
  - Hold `\` to see the before image.
- **Navigation:**
  - ← → / h l move by frame; ↑ ↓ / j k by strip in Review and by page in Strip/Single. In the library, `j k` move by roll (by grid row in sleeves), `gg` goes to the first roll and `G` to the last.
  - `Enter` opens the roll page, `o` opens scanning, `Space` opens the sleeve page.
- **Esc:** closes an overlay first. Otherwise it goes back to the **page you came from** (it keeps a history). `Ctrl [` steps up a level; Ctrl L goes to the library.
- **Other keys:** Ctrl E export, Ctrl I import, Ctrl Z undo (corrections, states and deleted variants), B cycles the surround of the current view.
- **Dialogs:**
  - Focus moves to the main button when a dialog opens.
  - Tab stays inside the dialog.
  - Space and Enter from outside a dialog are ignored.
  - Buttons reached with Tab get a 1px orange outline, 2px out.
- **Same-day rolls:** a new roll whose date clashes gets the suffix " · N" and the next `seq`.

## State (as prototyped)
- `screen`: library | roll | import | scan | detail.
- `rolls[]`: `{id, name, seq, stock, process, iso, format, bw, from, to, shotSort, camera, lens, notes, offline, path, levels, frames[], pick:{s,v}, scans:[{name, date, setup, flat, variants:[{name, acc}]}]}`.
- `frame`: `{n, cast{d,c,m,y,k}, steps{d,c,m,y,k}, state, seed}`.
- UI state:
  - Library: `active`, `libView`, `libSel`, `sleeveOpen`, `sort`, `search`, `flt{process, format, status, camera, year}`.
  - Review and Edit: `reviewMode` (grid, strip, single), `surroundReview`, `surroundEdit`, `detailTab`, `before`.
  - Roll page: `rowSel{s,v}`, `formFocus`.
  - Overlays: `overlay` (keys, export, remove, delVar), `palette`.
  - Pickers and import: `dp` (date picker), `stockQ`, `imp{…}`.
  - History: `undo[]`, plus the navigation history used by Esc.
- The exposure verdict is fake here; compute it from real histograms in the app. Thresholds as prototyped: clipping above 3%, dark or bright beyond ±0.7 EV from middle grey.

## Design tokens
See `design-tokens.json`. Key values:
- **Backgrounds:** app `#0b0b0b`, panel `#111`, raised `#141414`, hover `#1e1e1e`, selected `#2a2a2a`, input `#0f0f0f`.
- **Lines:** `#1d1d1d`, `#2e2e2e`, `#3a3a3a`, `#6a6a68`.
- **Text:** `#e6e6e3`, `#a3a3a0`, `#8f8f8c`, `#72726f`, `#5a5a58`, disabled `#3a3a39`.
- **Accent:** `oklch(0.74 0.16 58)`, with dark text `#1a0d00` on accent fills.
- **Film:** base `#050505`, perforations `#2b2b2b`, edge print `oklch(0.60 0.09 60)`.
- **Type:** IBM Plex Sans 400/500/600 and IBM Plex Mono 400/500/600. Sizes 9.5 (badges), 10.5 (labels, +.16em), 12–13 (body), 15 (headings), 20 (titles), 22–44 (readouts).
- **Radius:** 2 (badges), 3 (controls), 4 (dialogs).
- **Sizes:** headers 44/48, controls 28/32, key caps 18, hint line 32, edit deck 214, review bar 68.
- **State badges:**
  - AUTO: grey text, `#3a3a3a` border.
  - CORRECTED: light text, `#7a7a78` border.
  - ACCEPTED: `#d9d9d6` fill, dark text.
  - SKIPPED: dashed border, strike-through.

## Assets
There are no custom assets. Fonts come from Google Fonts (IBM Plex). The photos are picsum.photos placeholders. The only glyphs are the text characters ▸ ▲ ‹ › ◂ ▮ ▪ ▫ □; there are no icon sets or SVG illustrations. Histograms are generated SVG paths.

## Files
- `Film Converter v3.dc.html`: the final prototype, with all screens and key handling.
- `Design System.dc.html`: token and component specimens.
- `design-tokens.json`: tokens to sync.
- `support.js`: the runtime needed to open the `.dc.html` files.

Earlier explorations stay in the design project (v1 has decks A and B, v2 has the first unified scan/detail layout); v3 replaces them.


---

# M2 additions — Film Converter v4

> **Superseded where it conflicts with "v6 — current" below.** Read v6 first.

`Film Converter v4.dc.html` is v3 plus the screens below. Every new state has an entry in the SCREENS tab (prefixed "M2 ·"). v3's keys are unchanged.

## Rules added
- **Nothing on a photo is orange.** Crop box, handles, corner handles, sample rectangles, zoom viewport and clipping patterns are `#f2f2f2` with a 1px dark outline (`rgba(0,0,0,.7)`). The area outside a crop is dimmed with `rgba(0,0,0,.6)`.
- **Scope is labelled.** Controls that change every frame of the scan's variant sit under an "ALL FRAMES · every frame of Scan 1 · neutral" heading and carry a small `ALL` tag (`ScopeTag`). Frame settings sit under "THIS FRAME · frame N".
- **Changed values are orange.** Slider value fields and the selected segment turn orange when they differ from the default. A dot after the tab name marks tabs with changes, and the tab row's `TabDiff` lists them ("EXP +0.4  CON +12  Punchy").

## Deck controls (`DetailControls`, `DeckControl`, `Slider`, `Segmented`)
- **Layout:** grid `repeat(auto-fill,minmax(250px,1fr))`. Each row has a 104px label column and the control.
- **Slider:** 2px track, the default marked with a 1px tick, a fill from the default to the value, a 5×14 thumb, and a 64px value field you can type in.
  - Keyboard: `↵` on a focused slider moves into the field. In the field, `↵` commits and `Esc` reverts.
  - Mouse: double-click the slider to reset it.
- **Keyboard for all controls:**
  - `Tab` / `⇧Tab` cycle through the deck's controls (Tab from the image enters the deck).
  - `↑ ↓` adjust the focused control, `⇧` for coarse steps. On a segmented control they step to the next or previous option.
  - `⌫` resets the control to its default.
  - `Esc` sends focus back to the image, so the correction keys work again. While a control has focus, the correction keys are ignored.
  - Focus is a 1px orange outline, 2px out.
- **The deck grows to 272px on the Levels tab** (otherwise 214px).

Tabs:
- **Film** (all frames): film type C-41 / B&W, with E-6 struck through and listed as not supported yet. On B&W, the source channel: Luminance / R / G / B. The stock is a note.
- **Base** (all frames): Auto or Manual, and an R · G · B density readout. "Sampled from frame N · the rebate" when manual. Sample region… opens the base eyedropper.
- **Levels:**
  - This frame: follows Scan / Roll / Own auto / Locked, and "Lock current levels". When locked, the readout says LOCKED.
  - Black and white points per channel, ±0.50 in 0.01 steps (0.1 coarse), with a Linked / Separate switch, plus an "In use" readout of Lo–Hi per channel.
  - All frames: Roll / Frame mode, clip low and clip high (0–5% in 0.05% steps, 0.1% default), and clipping warnings (`J`).
  - The middle column becomes `LevelsHistogram`: density curves per channel with black and white points marked.
- **Tone:** Exposure ±3 EV in 0.1 steps, Contrast ±100, and a preset: Neutral / Soft / Punchy.
- **Color:** Temperature, Tint and Saturation (±100), and Pick neutral…. On B&W the whole tab is greyed out (opacity .38, not focusable) under "OFF ON B&W ROLLS".
- **Lens** (all frames): k1 ±0.10 in 0.001 steps, defaulting to the setup's value. Perspective: Auto (from corners) or Off. For this frame: the corners status (DETECTED / PLACED, plus CHECK CROP), Edit corners…, and Detect frame again.
- **Crop:**
  - Aspect: Film (the format's own), 3:2, 6×4.5, 6×6, 6×7, 6×9, 65:24 or Free, with Landscape or Portrait.
  - Straighten ±10° in 0.1° steps. Rotate 0/90/180/270 (`[ ]`) and Flip (`H`).
  - Edit crop (`C`) and Reset to detected frame.

## Modes in Edit (`ModeBar` 44px above the deck)
In every mode, `↵` applies and `Esc` cancels; Enter never accepts the frame here. The correction keys are off while a mode is open.
- **Crop (`C`, `CropOverlay`):**
  - The uncropped, straightened frame as large as possible, with a `CropBox` and 8 `CropHandle`s. A thirds grid shows while dragging. The aspect is kept unless it is Free.
  - `CropReadout` above the frame: "3712 × 2475 px · 3:2 landscape · −0.4°".
  - Keys:
    - Arrows move the box (⇧ ×10).
    - Alt+arrow pushes that edge out; Alt+⇧+arrow pulls it in.
    - `, .` straighten by 0.1° (⇧ 1°).
    - `O` swaps landscape and portrait.
    - `⌫` resets to the detected frame.
- **Frame corners (`CaptureView`, `CornerHandle`):**
  - The whole capture: black holder, rebate, sprocket holes with backlight on 35mm, edge print, the neighbouring frames, and the keystoned frame.
  - Four handles and the outline in neutral white. A 176px round loupe at 5× follows the selected corner.
  - The tag reads DETECTED or PLACED. When detection was unsure, the bar says "Detection was unsure — check every corner".
  - Keys: `Tab` / `⇧Tab` choose the corner, arrows move it (⇧ ×10), `N` toggles negative or converted, `⌫` goes back to the detected corners.
  - Apply sets PLACED and clears CHECK CROP.
- **Base eyedropper (`RegionTool` kind base):**
  - Uncrops to the whole capture, shown as the negative (`N` toggles to converted). The current crop is outlined with a neutral dashed line.
  - Draw or drag the rectangle with the mouse. Keys: arrows move it, Alt+arrow grows it, Alt+⇧ shrinks it. Ctrl = / − zooms 1–8× and follows the rectangle.
  - The bar shows what is under the rectangle (REBATE / IMAGE AREA / SPROCKET HOLE / HOLDER) and its R · G · B.
  - "Use as film base" is enabled only on the rebate. It applies to all frames and works on any frame, the leader included.
- **Neutral picker (`RegionTool` kind neutral):** a rectangle on the photo. The bar shows the patch's R · G · B and the resulting temperature and tint. Apply sets them.

## Zoom, before/after, clipping
- **`ZoomControl`** (bottom-left of the light table): FIT · 100% · − · readout · +. Zoom steps are 25%, 50%, 100%, 200% and 400%.
- **Pan** by dragging the photo, or with Alt+arrows (⇧ further), because ← → still move between frames.
- **`ZoomNavigator`** (bottom-right, up to 150px) appears when zoomed past the window. Its neutral rectangle shows the view, and you can drag it.
- **Full resolution** fills in from the top: the hi-res image's clip-path is revealed over the preview. The control shows "DETAIL 46%", then "FULL RESOLUTION". There is no spinner on the photo.
- **Before/after:** the before badge says BEFORE · AUTO or BEFORE · UNCORRECTED, per Preferences.
- **`ClipOverlay`** (`J`): diagonal stripes mark clipped highlights and dots mark clipped shadows, both neutral. `ClipLegend` in the histogram column explains them, with percentages.

## Copy and paste
- **Ctrl C** copies the frame's settings.
- **Ctrl V** pastes them using the last selection. Toast: "Pasted to frame 17: Lab, levels, tone, color, straighten, rotate, flip".
- **Ctrl ⇧ V** opens `PasteDialog`, with 1–4 to toggle Lab steps / Levels / Tone and color / Straighten, rotate, flip. "NEVER PASTED: crop and frame corners".
- **Ctrl ⌫** resets Lab, levels, tone and color, and keeps the crop, corners, straighten, rotate and flip.

## Frame detection
- **`CheckCropNote`:** a dashed "CHECK CROP" in the caption, shown in Overview, Strip, Single and the Edit frame panel. Sample: CineStill frame 22, a dark night frame.
- **Import progress (`ImportStages`):** Reading RAW files · Detecting frames ("1 to check · frame 22 has no clear edge") · Rendering previews.

## Roll page
- **Variants:**
  - N: new variant from auto.
  - Ctrl D: duplicate the variant. The copy shows "copy of neutral".
  - R or F2: rename inline (`InlineRename`; ↵ saves, Esc cancels).
- **`ScanCard`:**
  - The setup name, plus its lens and magnification.
  - Change setup… (U): pick a setup, then a confirm dialog: "Every variant of Scan 2 is rendered again…".
  - Remove scan… (⇧⌫): the confirmation says no files are deleted and names the new pick if needed. A scan that is the roll's only one removes the roll.
  - A missing flat-field shows FLAT-FIELD MISSING (filled) and Locate….

## Offline scans: after Locate…
`FolderPickerStub` stands in for the native picker; each folder gives one outcome:
- Same drive → back online, with a toast.
- Renamed drive → `RelinkNotice` lists the other offline scans found at the same new place (sample: Gold 200 · May 2026).
- A different scan → `RelinkError`: Expected vs Found, "Import as a new scan instead" and "Choose another folder…".
- RAW files only, no saved state → relinked, with a toast saying the RAW files match.

## Scan-setup library (`SetupLibrary`)
Opens from the roll page (U / Change setup…), from import's Manage setups…, and from the palette.
- **List:** sorted by last used, with the first marked LAST USED and preselected at import. Each row shows the name, lens · magnification · k1, a FLAT OK / CLIPPED / UNDEREXPOSED / MISSING / NONE badge, and "N scans · last used".
- **Detail:** name, lens, magnification and k1 fields.
  - `FlatFieldCheck` lists problems as text.
  - Replace flat… checks the new file and lists problems ("Underexposed — 41% of full scale", "Different orientation…") with Choose another… / Use anyway, or "Use this flat" when it is OK.
- **Copies:** "Each scan keeps its own copy of the setup it was made with…". Deleting asks to confirm: "Delete — 12 scans keep their copy".
- **Keys:** ↑ ↓ j k choose, ↵ edits the name (or picks, in pick mode), N new setup, Tab fields, Esc close.

## Preferences (`PreferencesSheet`, Ctrl ,)
- **Correction keys:** key preset Letters or Numpad (7 4 · 8 5 · 9 6 · + − · * /), invert density and invert colour, each with a line explaining what + does.
- **Step sizes:** density, colour and contrast, and the Shift multiplier (×2, ×4, ×8 or ×10).
- **Preview rendering:** Auto / GPU / CPU, with the GPU self-test result as text and "Run the self-test again".
- **Before/after:** what holding \ shows, Auto or Uncorrected.
- **Keys:** the same as the deck controls (Tab, ↑ ↓, ⌫).
- **`CpuPreviewBadge`:** a dashed "CPU PREVIEW" in the scanning header when the GPU self-test failed and rendering isn't forced to CPU.

## New state (as prototyped)
- **Per frame:**
  - `frame.adj` holds exp, con, preset, temp, tint, sat, str, rot, flip, crop {x,y,w,h} (normalised), aspect, orient, lvl, locked, bp[3], wp[3], linked, corners [[x,y]×4] (capture-normalised) and placed.
  - `frame.check` marks an unsure detection.
- **Per scan variant (all frames):** `roll.ss` holds film, src, base, baseRGB, baseFrom, lvlMode, clipLo, clipHi, k1 and persp. Undo covers it.
- **Scans:** `scan.setupId` and `scan.setupCopy` (the scan's own snapshot), plus `scan.flatMissing`.
- **UI:** `mode` (crop, corners, base, neutral), `draft`, `zoom`, `pan`, `clipOn`, `clipbd`, `pasteSel`, `prefs`, `setups` and `gpuFail`.


---

# v6 (superseded by v7 where noted)

`Film Converter v6.dc.html` is the approved design. Where this section conflicts with the v3 or v4 notes above, this section wins. Every state has an entry in SCREENS.

## Product stance
This is a purist conversion tool, so creative edits stay in Lightroom or similar. There are no Exposure or Contrast sliders, no tone presets, no Temperature or Tint, no aspect-ratio crops, and no roll-wide default crop. The Lab steps are the only tone and colour controls.

## Edit view layout (replaces v4's bottom deck)
- **Light table and sidebar:** the light table fills the left, and `EditSidebar` sits on the right.
  - Default width 380px. `SidebarResizeHandle` on its left edge drags it between 320 and 560px; double-click resets to 380px.
  - `Ctrl+B` hides the sidebar. A "SIDEBAR · Ctrl B" chip at the top right of the light table brings it back.
  - The width and the hidden state are remembered (localStorage `fc.sbW` and `fc.sbHidden`).
- **Sidebar order, top to bottom:**
  1. **Tabs:** Lab · Base · Levels · Frame · Export, on keys `1`–`5`. Each tab is as wide as its label; together they spread evenly (space-between, at least 10px apart) and wrap if the sidebar is narrow. Tabs are 24px tall. A dot after the label marks a tab with changes, and `TabDiff` lists the changed values.
  2. **Histogram.**
  3. **`SidebarControls`:** fills the remaining space, with overflow auto.
  4. **Frame panel, pinned at the bottom on every tab:** it has a top border and a #0d0d0d background, and holds:
     - the frame number and state badge
     - the EV readout
     - the roll navigator
     - Accept ↵ / Prev = / Skip X / Auto ⌫
- **`KeyHintLine`:** spans the full window width under both the light table and the sidebar, and scrolls sideways if it's too long.

## Lab tab (`StepReadoutLarge`)
- **Six integer steps in two framed panels** (1px #242424, 3px radius, padding 6/8/8):
  - **TONE:** Density D · Contrast K · Saturation S.
  - **COLOUR:** Cyan C · Magenta M · Yellow Y. Its header row also holds Pick neutral… and Reset colour (20px buttons).
- **`StepColumn`:** label, then a + button, then the value (mono 19px; orange when not 0), then a − button.
  - The buttons are 24px key caps showing the key, e.g. "+ W".
  - The tooltip gives the direction: "Cyan − (J) · more red".
- **`ColourHint` dot (7px) on each button:**
  - C: cyan / red. M: magenta / green. Y: yellow / blue. All are oklch, L .72/.66, C .11.
  - D: a black dot with a grey ring on +, a white dot on −.
  - K: a half-black, half-white dot on +, grey on −.
  - S: a muted colour wheel on +, grey on −.
  - The dots are sidebar-only and never touch the photo. They are hidden on B&W.
- **Steps object:** `{d,c,m,y,k,s}`. Older frames without `s` get 0, and NaN values are reset to 0 on edit.
- **B&W rolls:** C, M, Y and S are greyed out, and pressing their keys shows a toast.
- **Pick neutral:** writes C/M/Y steps (shown in the toast as "C−1 M+2 Y−1").

## Keys (replaces v3/v4 correction keys)
- **Letters preset, + on the top row and − on the home row:**
  - Left hand, TONE: `W/S` density · `E/D` contrast · `R/F` saturation.
  - Right hand, COLOUR: `U/J` cyan · `I/K` magenta · `O/L` yellow.
- **Numpad preset:** 7/4 D · 8/5 C · 9/6 M · +/− Y · */÷ K · ./0 S.
- **Moved keys:**
  - Flip: `H`.
  - Clipping warnings: `P` (was J).
  - Duplicate variant: `Ctrl+⇧+D`.
- **`Ctrl+D` / `Ctrl+U`:** scroll half a page down or up, everywhere. Inside a dialog they scroll the dialog. In the library and review overview they move the selection like nvim:
  - The selection stays if it's still on screen.
  - If it scrolls off, it jumps to the top row (Ctrl+D) or the bottom row (Ctrl+U).
  - In review, the frame keeps its position within the strip.
- **Review:** h/j/k/l and the arrows keep navigating. Correction keys there only show "press Z to edit".
- **Focused toggles and selects:** `↵` / Space go to the next option, `⇧↵` to the previous, wrapping round and skipping disabled options. `↑` / `↓` still work.
- **The shortcut sheet and hint line follow the key preset, the invert settings and the Shift multiplier.**

## Base tab
- **Film base: Auto / Manual.** The explanation is a tooltip on the label, not a line of text.
- **Manual starts the base eyedropper:** the view uncrops to the whole capture as a negative.
- **While sampling:** an instruction line shows ("click or drag on the unexposed film edge, ↵ to use it, Esc or another tab cancels"). Leaving the Base tab cancels sampling.
- **Below the toggle:** the base density R·G·B readout, and either "Sampled from frame N" (Manual) or "Estimated from every frame" (Auto).

## Levels tab: three numbered steps
1. **AUTO LEVELS · THIS FRAME:**
   - Black & white: Auto or Locked.
   - The "Now" / "Locked at" Lo–Hi readout per channel.
   - Whole roll vs each frame is set on the roll page.
2. **CLIPPING (all frames):** Shadows % and Highlights % (0–5%, step 0.05%, default 0.10%, tagged ALL), and Show on frame `P`.
3. **BY HAND · THIS FRAME:**
   - Fine-tune is Off by default. On shows Channels (Linked / Separate) and the black and white point sliders (±0.50).
   - It is forced On when a frame has non-zero points, and switching it Off resets them.
- **The explanations are tooltips on the labels** (see `LabelTip`).

## Frame tab (replaces Lens and Crop)
- **The tab holds, in order:**
  1. Corners status DETECTED / PLACED, plus CHECK CROP.
  2. Edit corners… and Detect frame again.
  3. Perspective Auto / Off. It is per frame, in `frame.adj.persp`.
  4. Orientation.
  5. Straighten ±10°.
  6. Rotate (`[ ]`) and Flip (`H`).
  7. Edit crop (`C`) and Reset.
- **Lens distortion k1:** not in Edit. It comes only from the scan setup (setup library).
- **Crop mode:** shows the whole uncropped frame, and the crop box is limited to the picture (no margin outside it). There is no aspect picker.
- **Editing corners:** the frame keeps its shape. The corners only outline it; there is no warping preview.

## Export
- **Export tab:** Format / Color space / Size, plus "Export this frame…" (`Ctrl+⇧+E`) and "Export…" (`Ctrl+E`).
- **Export dialog, Whole roll / This frame:**
  - With some frames accepted: "Export N accepted", plus "Export all N" when unaccepted frames exist.
  - With none accepted: the main button becomes "Export all N" (skipped frames excluded), with the note "No frames accepted yet."
  - With every frame skipped: the button is disabled, with "Every frame is skipped — nothing to export."
  - **This frame:** always exports, skipped or not. The note is just "Exports with the current settings."

## Roll page
- **Conversion section:**
  - Process: C-41 / B&W / E-6 (not supported yet).
  - On B&W, "B&W made from" Luminance / Red / Green / Blue, each with a one-line explanation.
  - Auto levels from: Whole roll / Each frame.
- **Removed:** default crop and the clip sliders (clipping lives in Edit → Levels).
- **Controls:** the same DeckControl keyboard model as the sidebar.

## Library
- **`FilterBar`:** one line that scrolls sideways when narrow. **Clear** sits straight after the FILTER label. It is greyed out with no filters; when filters are on it shows their count in orange inside the button ("Clear 2").

## Tooltips (`LabelTip` + `InfoTipPopover`)
- **Labels with a tooltip:** a faint dotted underline (#5a5a58, offset 3px) and the help cursor.
- **On hover:** a single `position:fixed` popover, 240px wide, #161616 with a #3a3a3a border, 12px/1.45 text. It opens 6px below the label, flips above it when there's no room, and is clamped inside the viewport.
- **Closing:** it closes on mouseleave and on any scroll.
- **Labels wrap** and are never cut off.
- **Model:** add `tip:'…'` to any control.

## Removed since v4 (do not build)
- The Film, Tone, Color and Lens tabs.
- Exposure, Contrast and Saturation sliders and tone presets (use D/K/S).
- Temperature and Tint.
- Edit's aspect picker and the roll default crop.
- The per-frame "levels follow Scan / Roll / Own auto" choice.
- The ? info squares.
- The Prev/Edit buttons duplicated in the review deck.


# v7 — current (build from this; v6 below still applies except where this section says so)

M3 adds export: complete settings, a dialog that reaches them from anywhere, and a background queue. Prototype: `Film Converter v7.dc.html` — every new state has an `M3 ·` entry in the SCREENS tab.

## Concepts
- **Export settings belong to the user, not the roll.** One remembered set (`xs`, persisted) used by every export from any roll: format, compression/quality, colour space, size, file name template, destination, if-a-file-exists. No `ALL` tags; a quiet line at the top of the settings says "Your settings — every export, from any roll, uses them."
- **Exports are jobs in a queue** that run in the background. The app stays usable; a new export waits its turn. A job snapshots its frames, names and settings when Export is pressed — later edits never change a queued job. Cancelling keeps the frames already written.
- **File names** are always lowercase with underscores: any char outside `a–z 0–9 _` → `_`, runs collapse, none at the ends. Applied to each token value and to literal text, per path segment (`/` makes a subfolder). Extension `.tif` / `.jpg`. Duplicate names within one export get `_2`, `_3`.
- **Tokens:** `{original} {roll} {stock} {scan} {variant} {frame} {n} {shotDate} {scanDate}`. Number tokens (`scan frame n`) take a width: `{frame:02}`.
- **Destination:** "Beside the RAW files" = `<roll path>/<scan-n>/export`, or "A folder…" (one remembered folder, via the system picker).
- **If a file exists:** Keep both (default, `_2`), Skip, Replace. Never overwrite silently.
- **Export guard (FR-LAB-12)** unchanged: accepted frames by default, or every non-skipped frame; This frame exports even a skipped frame. **B&W rolls write greyscale** (shown as "· greyscale" in the settings line and result).

## Edit · Export tab (`ExportSettings`)
Same sidebar style as other tabs (104px label column, `Segmented` / `Slider`, `LabelTip` on every label). Groups:
- **FILE** — Format `TIFF 16-bit | JPEG 8-bit`; with TIFF: Compression `Deflate · lossless | None`; with JPEG: Quality slider 1–100 (default 92, typed value box); Colour space `sRGB | Adobe RGB | ProPhoto` (tooltip says when); Size `Full | Long edge` + px field (↑↓ 100 px, ⇧ 1000 px, type a value, 500–20000). v6's Proxy is gone.
- **NAME** (`TemplateField`, `TokenList`, `TokenCompletion`) — text field; token chips below insert at the caret (mouse); typing `{` or `Ctrl Space` opens a completion list filtered as you type (↑↓ choose, ↵/Tab insert, Esc close) showing each token's value for the frame on show. Live result: `→ portra_400_aug_2026_07.tif` + "frame 7". Errors (`TemplateError`): a white NAME ERROR tag, the message (unknown token with a "did you mean", unclosed brace, stray `}`, width on a text token, bad width, empty name), the template echoed with the bad part underlined and "characters 1–5". Export is refused until fixed.
- **DESTINATION** (`DestinationControl`) — Where `Beside the RAW files | A folder…`, the resulting path (middle-cut, full path in tooltip; "· read-only drive" when relevant), Choose… for a folder; If a file exists `Keep both | Skip | Replace`.
- Buttons as v6: Export this frame… `Ctrl ⇧ E`, Export roll… `Ctrl E`.
Values that differ from the default are orange, as everywhere.

## Export dialog
v6 dialog (title, scope Whole roll / This frame `F`, NOT ACCEPTED block, skipped list, Cancel, Export all N, orange primary; all v6 states) plus:
- Header summary names scan and variant; from the library or roll page it adds "· the roll's pick".
- `ExportSettingsLine`: a **Settings ▸** toggle (`S`) and one line: `TIFF 16-bit · Adobe RGB · full size` / `JPEG 85 · sRGB · 3000 px`. Open, it shows the same `ExportSettings` controls inside the dialog (no export buttons). Closed, the dialog stays compact. This is how Review, the roll page and the library reach the settings.
- `ExportTarget`: `→ <destination>/` (middle-cut, tooltip has the whole path) and the first names `1122907.tif, 1122908.tif, …` (tooltip lists them).
- `ExportBlocked` (dashed box, primary disabled, its button takes ↵/A): file name error → "Fix the file name" (opens settings, focuses the field); "A folder…" with none set → "Choose…"; scan folder read-only → "Choose a folder…". Offline roll: v6 toast, no dialog.

## Queue
- `ExportIndicator` — bottom-right, overlaid on the right end of the 32px key-hint line on library, roll page, Review and Edit (never over a photo): `EXPORTING 12/36`, a 72×2px neutral bar, `+1 waiting`, `Ctrl J`. Idle with finished jobs: `EXPORTS 2 finished · 1 failed`. Click opens the queue.
- `ExportQueue` panel (`Ctrl J`, the indicator, or the palette) — anchored bottom-right, 540px. Order: running, waiting (in order), then finished (newest first). Each `ExportJob`: roll · scan · variant, state tag (EXPORTING / WAITING · n / DONE / DONE · n FAILED / CANCELLED), destination, the settings snapshot, progress `12/36` + "writing dsc_0751.tif · frame 16", counts and what happened (`2 kept both (_2)`, `3 skipped (already there)`, `n replaced`), failed frames listed with reasons (`FailedFrames`), Cancel / Show in Finder (Show in folder on Windows/Linux — `platform` tweak). Keys: j k / ↑↓ choose, ⌫ cancel, ↵ show in Finder, C clear finished, Esc close.
- Review's bottom bar shows `EXPORTING 12/36` as text beside its Export button when this roll is in the queue. No marks on frames.
- `ExportToast` (bottom-right, 9 s): `36 frames exported → …/scan-2/export` + extra lines (kept/skipped/replaced, first failure reasons), Show in Finder, and "Show what failed" when `35 of 36 exported · 1 failed`. A failed frame (disk full, folder not writable, RAW gone) never stops the others.
- Cancel: toast "Export cancelled · the 12 frames already written stay in …".
- `QuitWhileExporting` (`Ctrl Q` / palette): "The export of … stops at 12 of 36. The 12 frames already written stay in: <path>" + waiting jobs dropped; Keep exporting (Esc) / Quit and cancel the export (↵).

## Keys added
`Ctrl E` export (everywhere) · `Ctrl ⇧ E` this frame (Review, Edit) · `Ctrl J` export queue (everywhere) · in the queue `⌫` cancel the selected job · in the file name field `{` or `Ctrl Space` token list · dialog `S` settings · `Ctrl Q` quit. All are in the shortcut sheet (EXPORT, EXPORT QUEUE) and the palette (Export this frame…, Export queue, Export settings…, Clear finished exports, Quit). Text fields take keys while focused; Tab leaves them in order, Esc leaves them.

## New state (as prototyped)
`xs` (export settings, localStorage `fc.xs`), `xsOpen` (dialog settings), `xac` (token completion), `xEdge` (long-edge draft), `jobs[]` ({rollId, title, scan, variant, dest, settings, exists, items[{n,name}], done, status running|waiting|done|cancelled, fails[{n,name,reason}], kept, skipped, replaced}), `qSel`, `xToast`; roll flag `readonly`. Sample RAW names: Portra `1122907…`, CineStill `dsc_0736…`.
