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
