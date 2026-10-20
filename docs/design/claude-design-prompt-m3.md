How to use this file: paste everything below the line into Claude Design
(claude.ai/design), in the project that holds `Film Converter v6`, so it
builds on the approved design. The product decisions behind this brief are
in `SPEC.md` §5.3, §5.4 (FR-LAB-12), §6.9 and §7.4. The approved v6 handoff
is in `docs/design/handoff` ("v6 — current" in its README).

---

# Design brief: film-converter, the M3 export screens

Extend the approved prototype, **Film Converter v6**, with the export screens
and states below. Keep everything already designed: the visual rules, the
tokens, the components and the keys. Change an existing screen only where this
brief says so. The target is unchanged: a desktop app in a web view, windows
from 1280×800 to 2560×1440, dark only, keyboard first, and everything also
works with a mouse.

## The rules that matter most here

- The only colour on screen is the photos and the orange accent, used only
  for keyboard focus, the active-frame marker, primary actions and values that
  differ from their default. Progress bars and queue states are neutral
  unless they are one of those.
- States, values, counts, paths and file names are text. Numbers, paths and
  file names are IBM Plex Mono with tabular figures.
- **Every control can be reached from the keyboard**, with v6's model:
  `Tab` / `Shift+Tab` move between controls, `↑` / `↓` adjust the focused one
  (`Shift` for coarse steps), `↵` / `Space` pick the next option and `⇧↵` the
  previous, `Backspace` resets it, and `Esc` sends focus back to the image. A
  text field takes the keys while it has focus; `Esc` leaves it.
- Explanations are tooltips on labels (v6's `LabelTip`), not lines of text.

## Concepts this brief adds

- **Export settings are the user's, not the roll's.** One set, remembered,
  used by every export from any roll: format, compression or quality, colour
  space, size, the file name template, the destination, and what happens when
  a file already exists. So the Export tab carries no `ALL` tags; make clear in
  a quiet way that these settings apply to every export, not to this frame or
  this roll.
- **Exports run in the background.** The app stays usable while frames are
  written: you can keep correcting, open another roll, or start another
  export, which waits its turn. Each export is a job in a queue, with
  progress, and it can be cancelled. Frames already written stay when a job is
  cancelled.
- **An export writes exactly what the frame showed when you pressed Export.**
  Changing a frame afterwards doesn't change a job already queued.
- **File names are always lowercase, with underscores, never spaces or
  dashes.** The app turns every name into that form: anything other than
  `a–z`, `0–9` and `_` becomes `_`, repeated underscores become one, and none
  are left at either end. "Portra 400 · Aug 2026" in a name becomes
  `portra_400_aug_2026`. Show names that way everywhere.
- **File name templates.** A template is text with tokens in braces, each
  replaced by the frame's value when it's written:

  | Token | Gives | Example |
  |---|---|---|
  | `{original}` | the RAW file's name, without its extension | `dsc_0751` |
  | `{roll}` | the roll's name | `portra_400_aug_2026` |
  | `{stock}` | the film stock | `kodak_portra_400` |
  | `{scan}` | the scan's number in its roll | `2` |
  | `{variant}` | the variant's name | `neutral` |
  | `{frame}` | the frame's number on the roll (the edge print's) | `7` |
  | `{n}` | the frame's place in this export, from 1 | `3` |
  | `{shotDate}` | the roll's first shot date | `2026_08_12` |
  | `{scanDate}` | the scan date | `2026_09_02` |

  Number tokens take a width with leading zeros: `{frame:02}` gives `07`. A
  `/` makes a subfolder: `{roll}/{original}`. The default template is
  `{original}`. Two frames that would get the same name are told apart by the
  app, so a template never stops an export for that.
- **Where files go.** By default into a folder named `export` beside the RAW
  files, in the scan's own folder. Or into one folder you choose, which is
  remembered.
- **Files that already exist are never overwritten without asking.** One
  setting decides, for every export:
  - **Keep both** (the default): the new file gets `_2` (`dsc_0751_2.tif`),
    or the next free number.
  - **Skip:** the existing file stays, and the frame isn't written.
  - **Replace:** the new file replaces the old one.
- **What an export includes** (the export guard, FR-LAB-12): accepted frames
  by default, or every frame that isn't skipped; skipped frames are never
  exported from a roll. "This frame" exports the frame on show, even a
  skipped one.
- **B&W rolls are written as greyscale files.**

## Screens and states

### 1. Edit's Export tab, complete

v6 has Format, Color space and Size, with "Export this frame…" and
"Export roll…". Complete it, in v6's sidebar style:

- **File:**
  - Format: TIFF 16-bit or JPEG 8-bit.
  - With TIFF: Compression, Deflate (lossless, the default) or None.
  - With JPEG: Quality, 1–100, 92 by default, a slider with a value you can
    type.
  - Colour space: sRGB, Adobe RGB or ProPhoto, Adobe RGB by default. A
    tooltip says when to choose which.
  - Size: Full, or Long edge with a pixel value you can type (for example
    3000 px). v6's "Proxy" goes.
- **Name:**
  - The template, as a text field.
  - The tokens: show them and let them be inserted at the cursor, with the
    mouse and from the keyboard. Propose how (for example a token list next
    to the field, or typing `{` opens a short completion list).
  - The result, live, for the frame on show: `→ portra_400_aug_2026_07.tif`.
  - When the template is wrong, say what and where, as text: an unknown token
    (`{rol}`), an unclosed brace, or a width on a token that isn't a number.
    Export is refused until it's fixed.
- **Destination:**
  - Where: "Beside the RAW files" (showing the path it gives, ending in
    `/export`) or "A folder…", with its path and "Choose…", which opens the
    system's folder picker (no need to design it).
  - If a file exists: Keep both, Skip or Replace.
- **The two buttons,** as in v6: "Export this frame…" (`Ctrl ⇧ E`) and
  "Export roll…" (`Ctrl E`).

Show: the tab at its defaults; JPEG with a quality set; a long edge; a
template with tokens and its result; a template with an error; a chosen
folder; and a focused control being changed from the keyboard.

### 2. The export dialog

Keep v6's dialog: the title, Whole roll / This frame (`F`), the NOT ACCEPTED
block with CORRECTED and AUTO frame ranges, the skipped list, the destination,
Cancel, "Export all N" and the orange primary button, with every state v6
already has (some accepted, none accepted, every frame skipped, This frame).
Add:

- **The settings it will use,** as one line: `TIFF 16-bit · Adobe RGB · full
  size` or `JPEG 92 · sRGB · 3000 px`.
- **The settings must be reachable wherever an export starts:** Edit, Review,
  the roll page and the library. Today they live only in Edit's Export tab.
  Propose how the dialog reaches them, for example a "Settings" toggle that
  opens the same controls inside the dialog. Keep the dialog compact when
  they're closed.
- **The destination and the first file name:** `→ /Volumes/Film/2026/
  portra-aug/scan-2/export/` and `1122907.tif, 1122908.tif, …`. Long paths
  are cut in the middle, with the whole path in a tooltip.
- **When the export can't start,** the primary button is disabled and the
  dialog says why, with a way on:
  - the template has an error: "Fix the file name" opens the settings;
  - "A folder…" is chosen but none is set: "Choose…";
  - the scan's folder can't be written to (a read-only drive): suggest
    choosing a folder;
  - the roll is offline: as v6, a toast, no dialog.
- **From the library and the roll page** (`Ctrl E`), the dialog exports the
  roll's pick: its header names the scan and the variant.

### 3. The queue and its progress (new)

- **While exports run,** a compact indicator, visible on every page (library,
  roll page, Review, Edit): for example `EXPORTING 12/36` with a thin neutral
  progress bar. It never covers a photo.
- **The queue panel** opens from the indicator, from a key (propose one) and
  from the palette. For each job:
  - the roll, scan and variant, and the destination;
  - its progress (`12/36`) and the frame being written;
  - waiting jobs, in order, after the running one;
  - Cancel, with the mouse and the keyboard. Cancelling says that the
    frames already written stay.
  - Finished jobs stay in the list until the panel is cleared, with their
    counts and "Show in Finder" (or "Show in folder" on Windows and Linux).
- **When a job finishes,** a toast: `36 frames exported → …/scan-2/export`,
  with "Show in Finder". Add what happened, as text, when it isn't plain: `2
  kept both (_2)`, `3 skipped (already there)`.
- **Failures:** a frame that couldn't be written (disk full, folder not
  writable, RAW file gone) doesn't stop the others. The toast says `35 of 36
  exported · 1 failed`, and the panel lists each failed frame with its reason
  as text.
- **Quitting during an export** asks first: the export is cancelled, and the
  frames already written stay.
- **On the frames:** a roll being exported needs no marks on its frames;
  if you show anything in Review (say, on the bottom bar's Export button), keep
  it to text and away from the photos.

Show: one job running and one waiting; the panel with a finished job and a
job with a failure; the finished toast; a cancelled job; the quit question.

## Keyboard additions (please make these work in the prototype)

v6's keys stay as they are, including the dialog's `↵` (export accepted), `A`
(export all) and `F` (switch the scope). These are new or newly wired:

| Keys | Action | Where |
|---|---|---|
| `Ctrl ⇧ E` | Export this frame… | Review, Edit |
| `Ctrl E` | Export… (the open variant, or the selected roll's pick) | Everywhere |
| propose | Open the export queue | Everywhere |
| propose | Cancel the selected job | The queue panel |
| propose | Insert a token in the template | The template field |

Pick keys that don't clash with v6's in the same context, and add every new
key to the shortcut sheet and the palette.

## Sample data

- v6's rolls, unchanged.
- **The settings:** TIFF 16-bit, Deflate, Adobe RGB, full size; template
  `{original}`; beside the RAW files; Keep both.
- **Another set** for the states: JPEG 85, sRGB, long edge 3000 px, template
  `{roll}_{frame:02}`, into `/Users/eva/Pictures/film`.
- **Jobs:** "Portra 400 · Aug 2026 · Scan 2 · neutral", 12 of 36 written;
  "HP5 · Jul 2026 · Scan 1 · default", 12 frames, waiting; "CineStill 800T ·
  Sep 2026", finished with 1 failure ("frame 22: the disk is full").

## What I'd like back

- **Film Converter v7:** v6 plus these screens, clickable, with the keys
  working, and an entry in the SCREENS tab for each new state.
- **The new components,** named with `data-component` (for example
  `ExportSettings`, `TemplateField`, `TokenList`, `DestinationControl`,
  `ExportQueue`, `ExportIndicator`), and any new tokens in the token file.
- **Updated handoff notes:** a "v7 — current" section in the README for the
  new screens and their behaviour.
