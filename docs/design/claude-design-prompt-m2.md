How to use this file: paste everything below the line into Claude Design
(claude.ai/design), in the project that holds `Film Converter v3`, so it
builds on the approved design. If you have them, attach a few whole camera
captures of negatives (film holder and rebate showing) with their converted
frames. The product decisions behind this brief are in `SPEC.md` §6.2–6.8,
§6.11, §6.12 and §7.4. The approved v3 handoff is in `docs/design/handoff`.

---

# Design brief: film-converter, the M2 screens

Extend the approved prototype, **Film Converter v3**, with the screens and
states below. Keep everything already designed: the visual rules, the tokens,
the components and the keys. Change an existing screen only where this brief
says so. The target is unchanged: a desktop app in a web view, windows from
1280×800 to 2560×1440, dark only, keyboard first, and everything also works
with a mouse.

## The rules that matter most here

- The only colour on screen is the photos and the orange accent, and orange
  never touches a photo. That now covers everything drawn **on** a photo too:
  crop boxes, handles, corner markers, sample rectangles, clipping overlays,
  zoom indicators. Draw those in neutral white and grey (with a dark outline
  where they need contrast), never in orange or any other hue.
- Values that differ from their default are orange, in the deck, as in v3.
- States, values and warnings are text. Numbers are IBM Plex Mono with
  tabular figures.
- **Every control can be reached from the keyboard.** `Tab` / `Shift+Tab`
  move focus between controls, `↑` / `↓` adjust the focused control,
  `Shift+↑` / `Shift+↓` in coarse steps, `Backspace` resets it to its default,
  and `Esc` sends focus back to the image, so the correction keys work again.
  Show the focused control clearly (the v3 focus style).

## Concepts this brief adds

- **Frame settings and scan settings.** Most settings belong to one frame
  (exposure, crop, straighten…). A few apply to every frame of the scan's
  variant: the film type, the film base, the levels mode and clip points, and
  lens distortion. The deck must make that scope obvious at a glance (for
  example a small `ALL FRAMES` label on those controls), so nobody changes a
  whole roll by accident.
- **The capture.** A camera scan shows more than the photo: the film holder
  (black), the film's unexposed rebate (bright orange on colour negative
  film), the sprocket holes on 35mm, and the frame itself. The app finds the
  frame automatically and crops to it. The user sees the whole capture only
  when placing the frame's corners or sampling the film base.
- **Detected or placed.** A frame's corners are either detected or placed by
  hand, and the UI says which. When detection isn't sure, the frame is marked
  for a check.

## Screens and states

### 1. Edit's deck: the tabs, with real controls

Keep the deck's layout (tabs on the left, the histogram, the frame panel on
the right) and the Lab tab as it is. Replace the other tabs' placeholder
controls with these. Keys `1`–`9` still choose the tabs. The deck may grow a
little if Levels needs it, but keep the frame as large as possible.

- **Film** (all frames):
  - Film type: C-41 or B&W. E-6 is shown as "not supported yet".
  - On B&W, the source channel: luminance (the default), R, G or B.
  - The stock, as a note.
- **Base** (all frames):
  - Auto or Manual.
  - The base as an R · G · B density readout.
  - "Sample region…" uncrops the view and starts the base eyedropper
    (screen 4). When the base is manual, say which frame it was sampled
    from.
- **Levels:**
  - This frame: follows the scan, roll levels, its own auto levels, or
    locked. A Lock action freezes its current levels; locked levels show it.
  - All frames: Roll or Frame mode, and the clip points low and high, in
    percent (0.1% each by default).
  - This frame's black and white points per channel (R, G, B), with a linked
    switch that moves all three together.
  - A readout of the levels in use, per channel (Lo and Hi). If it fits, a
    small density histogram with the black and white points marked on it.
  - Clipping warnings on or off (`J`).
- **Tone:** Exposure (EV, 0.1 steps), Contrast, and a tone preset: Neutral,
  Soft or Punchy.
- **Color:** Temperature, Tint and Saturation, and "Pick neutral…", which
  starts the neutral picker (screen 4). The whole tab is greyed out on B&W.
- **Lens** (all frames):
  - Distortion (k1), a small range around 0.
  - Perspective: Auto (from the frame's corners) or Off.
  - "Edit corners…" opens screen 3, and "Detect frame again".
- **Crop:**
  - Aspect: the format's own, 3:2, 6×4.5, 6×6, 6×7, 6×9, 65:24 or Free, with
    landscape or portrait.
  - Straighten, ±10° in 0.1° steps.
  - Rotate 90° (`[` `]`) and Flip (`H`).
  - "Edit crop" (`C`) opens screen 2.
- **Export:** unchanged.
- The compact readout in the tab row shows the open tab's values that differ
  from their default.
- Sliders show their value as a number you can type, mark the default on the
  track, and reset on double-click.

Indicative ranges, for the prototype: exposure ±3 EV; contrast, temperature,
tint and saturation −100 to +100; black and white points ±0.50 density in
0.01 steps; clip points 0–5% in 0.05% steps; k1 ±0.10 in 0.001 steps.

Show: tabs at their defaults and with changed values, Levels with a locked
frame, Color greyed out on a B&W roll, and a focused slider being adjusted
from the keyboard.

### 2. Crop mode (`C`)

- The frame uncropped (straightened, perspective applied), as large as the
  window allows, with the current crop box on it. The area outside the box is
  dimmed, neutrally. A rule-of-thirds grid shows while dragging.
- Drag an edge, a corner, or the whole box. The aspect is kept unless it is
  Free.
- The deck shows the Crop tab while crop mode is on: aspect, landscape or
  portrait, straighten, and reset.
- A small readout: the crop's size in pixels, its aspect, and the straighten
  angle.
- Keys: `Enter` commits and `Esc` cancels (in crop mode `Enter` does not
  accept the frame). Propose keys to nudge an edge or the whole box, to swap
  landscape and portrait, and to reset the crop to the detected frame, without
  clashing with v3's keys.

### 3. Frame corners (perspective)

- The whole capture: holder, rebate, sprocket holes and the frame. The
  frame's outline with four corner handles, and a loupe that magnifies the
  corner being moved.
- A label says whether the corners are DETECTED or PLACED.
- Keys: move between corners, move a corner (`Shift` for larger steps),
  `Enter` applies, `Esc` cancels, and one key goes back to the detected
  corners. Propose them.

### 4. Sampling a region

- **Base eyedropper:** the film base is only visible outside the crop, so
  starting the eyedropper **uncrops the view**:
  - It shows the whole capture, as in screen 3: holder, rebate, sprocket
    holes and the frame.
  - It shows it as the negative, as captured, where the orange film base in
    the rebate is easy to see. A toggle may switch to the converted image.
  - The current crop is outlined, neutrally, so you can still tell where the
    photo is. Zoom works here too, because the rebate can be a thin band.
  - Drag a rectangle on the rebate. Show the sampled R · G · B and confirm
    with "Use as film base". It applies to all frames.
  - It works on any frame, a blank frame or the leader included.
  - Confirming or cancelling returns to the cropped frame.
- **Neutral picker:** on the photo, drag a rectangle on something that should
  be grey. Temperature and tint update.
- Both work from the keyboard too: move the rectangle, resize it, `Enter`
  samples, `Esc` cancels.
- The rectangles are neutral, never orange.

### 5. Zoom, before/after and clipping (Edit)

- Fit, 100% (full resolution), and zoom in and out in steps. Pan by
  dragging; propose keys for panning that don't clash with `←` / `→`, which
  move between frames.
- A zoom readout (FIT, 100%, 200%…), and a small navigator showing where you
  are when zoomed in.
- At 100% and beyond, full-resolution detail arrives after a moment: show it
  filling in, without a spinner over the photo.
- **Before/after** (hold `\`): the badge says which before it is. BEFORE ·
  AUTO is every correction off. BEFORE · UNCORRECTED is the plain inversion.
  The choice is made in preferences (screen 11).
- **Clipping warnings** (`J`): show clipped shadows and clipped highlights on
  the photo without colour, for example two distinct neutral patterns, and
  explain them in the deck.

### 6. Copying and pasting settings

- `Ctrl+C` copies the active frame's settings, and `Ctrl+V` pastes them onto
  the active frame. A toast says what happened ("Pasted to frame 14: Lab,
  levels, tone, color").
- What a paste includes: the Lab steps, the levels, the adjustments (tone
  and color), and straighten, rotate and flip, but never the crop or the
  frame's corners, because each frame sits in its own place on the film.
  Design a small dialog to choose which of these to paste, and propose its
  key.
- `Ctrl+Backspace` resets all of a frame's corrections except its geometry,
  with a toast.

### 7. Frame detection, in Review and Edit

- In Review, frames now show cropped to their detected frame.
- A frame whose detection wasn't sure shows a CHECK CROP note in its caption
  (text). Show it in the Overview and in Edit.
- Import's progress gains the frame-detection step.

### 8. The roll page's additions

- Rename a variant, inline. Propose its key.
- A new variant either starts from auto or duplicates the selected one
  (`Ctrl+D`). Show both.
- Remove a single scan from the library, not only the whole roll, with a
  confirmation that no files are deleted.
- Each scan card shows its scan setup. "Change setup…" picks another one from
  the setup library (screen 10). This renders every variant of that scan
  again, so confirm first.
- A scan whose flat-field file is missing shows FLAT-FIELD MISSING and
  "Locate…".

### 9. Offline scans and relinking

v3 already has the offline states. Add what happens after "Locate…". A
native folder picker opens (no need to design it), then one of:

- **Relinked:** the roll is back online, with a toast.
- **Relinked, and others found:** N other offline scans were found at the
  same new place (a renamed drive, say), and the toast or notice says so.
- **A different scan:** the folder holds another scan. Show an error, with
  "Import as a new scan instead".
- **No saved state, but the right files:** the folder has no saved state but
  holds this scan's RAW files. It is relinked.

While a scan is offline its thumbnails and metadata stay, and editing and
export are disabled, as in v3.

### 10. The scan-setup library (new)

A small library of scanning setups: the light, the lens and the flat-field
frame. It opens from the roll page, from import's scan-setup step ("Manage
setups…") and from the command palette.

- **The list:** each setup's name, lens, magnification, distortion (k1),
  flat-field file with its status (OK, clipped, underexposed or missing), the
  number of scans that use it, and when it was last used. The last used
  comes first; it is preselected at import.
- **Editing a setup:** name, lens, magnification and distortion, and
  replacing the flat-field file. A new flat is checked and its problems are
  listed as text: clipped, underexposed, or a different camera, size or
  orientation from the scans.
- **Deleting:** each scan keeps its own copy of the setup it was made with,
  so editing or deleting a setup never changes an existing scan. Say so where
  it matters.
- **Keys:** as on the roll page (`↑` `↓` `j` `k`, `Enter`, `Tab` through
  fields, `Esc`).

### 11. Preferences (small)

There is no settings screen yet. Design a compact Preferences overlay, opened
with `Ctrl+,` and from the palette:

- The key preset: Letters or Numpad.
- The step conventions: invert density, invert colour.
- The step sizes for D, colour and K, and Shift's multiplier.
- Preview rendering: Auto, GPU or CPU, with the GPU self-test's result as
  text.
- What before/after (`\`) shows: Auto or Uncorrected.

Also show the header note when GPU previews have fallen back to the CPU (a
CPU PREVIEW badge after the GPU failed).

## Keyboard additions (please make these work in the prototype)

v3's keys stay as they are. These are new (all from SPEC §7.4, except
`Ctrl+,`):

| Keys | Action | Where |
|---|---|---|
| `C` | Crop mode (`Enter` commits, `Esc` cancels) | Edit |
| `[` / `]` | Rotate 90° left / right | Edit |
| `H` | Flip horizontally | Edit |
| `J` | Clipping warnings | Edit |
| `Ctrl+=` / `Ctrl+−` | Zoom in / out | Edit |
| `Ctrl+0` / `Ctrl+1` | Zoom to fit / 100% | Edit |
| `Tab` / `Shift+Tab` | Next / previous control | Edit |
| `↑` / `↓` on a focused control | Adjust it (`Shift` for coarse steps) | Edit |
| `Ctrl+C` / `Ctrl+V` | Copy / paste settings | Review, Edit |
| `Ctrl+Backspace` | Reset all corrections except geometry | Review, Edit |
| `Ctrl+D` | Duplicate the variant | Review, Roll page |
| `Ctrl+,` | Preferences | Everywhere |

Where this brief asks you to propose keys (crop nudges, corners, panning,
choosing what to paste, renaming a variant), pick ones that don't clash with
v3's within the same context, and add them to the shortcut sheet.

The image changes can still be faked: the tone and colour controls with CSS
filters, the crop with clipping, the capture as a photo drawn inside a holder
and a rebate.

## Sample data

- v3's rolls, unchanged.
- **A capture** for screens 3 and 4: a 35mm colour negative, with the black
  holder around the strip, the orange rebate with sprocket holes and edge
  print, and the frame turned by about 1° and slightly keystoned. If I attach
  real captures, use them.
- **A frame detection wasn't sure of:** a dark night frame with no clear edge.
- **A scan whose flat-field file is missing.**
- **Setups:**
  - "Copy stand · LED panel · 60mm macro 1:1": used by 12 scans, flat OK.
  - "Old light box": flat clipped.
  - "Copy stand · Valoi": no flat-field.

## What I'd like back

- **Film Converter v4:** v3 plus these screens, clickable, with the keys
  working, and an entry in the SCREENS tab for each new state.
- **The new components,** named with `data-component` (for example
  `CropOverlay`, `CornerHandles`, `RegionTool`, `ZoomControl`, `LevelsPanel`,
  `PasteDialog`, `SetupLibrary`, `PreferencesSheet`), and any new tokens in the
  token file.
- **Updated handoff notes** for the new screens and their behaviour.
