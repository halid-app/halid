# Export

`Ctrl+E` exports the open roll (or, in the library, the selected roll's pick). `Ctrl+Shift+E` exports the frame on
show, or the selected frames.

## What goes

The export dialog lists the frames that aren't accepted yet, and offers:

- **Export accepted** (the main button, `Enter`): the frames you accepted;
- **Export all** (`A`): every frame, the skipped ones too;
- **Cancel**.

`F` switches between the whole roll and the frame on show. Exporting the frame on show always exports it, even a
skipped one.

## The settings

The export settings are yours, not a roll's: every export, from any roll, uses them. They're in Edit's **Export**
tab (`5`), and under *Settings* (`S`) in the export dialog.

- **Format:** 16-bit TIFF, Deflate-compressed (lossless, the default) or uncompressed, for further editing; or 8-bit
  JPEG, quality 92 by default, to share.
- **Colour space:** Adobe RGB (the default) for print and most editing, sRGB for the web and phones, or ProPhoto to
  keep every colour the film holds, with a 16-bit TIFF and a colour-managed editor. The profile is embedded. B&W rolls
  are written as greyscale files.
- **Size:** full resolution, or a long edge from 500 to 20000 px. Halid never enlarges.
- **File name:** a template of text and tokens. The default, `{original}`, is the RAW file's name. Type `{` for the
  tokens: `{original}`, `{roll}`, `{stock}`, `{scan}`, `{variant}`, `{frame}` (its number on the roll), `{n}` (its
  place in this export), `{shotDate}` and `{scanDate}`. Numbers take a width, `{frame:02}`, and `/` makes a folder.
  Names are lowercase with underscores: `Portra 400 · Aug 2026` becomes `portra_400_aug_2026`.
- **Where:** a folder named `export` in the scan's own folder (the default), or one folder you choose. A scan on a
  read-only drive asks for a folder.
- **If a file exists:** nothing is overwritten unless you say so. **Keep both** (the default) adds `_2`, or the next
  free number; **Skip** leaves the old file; **Replace** writes over it.

## Presets

A **preset** is a name for every export setting: "Archive, TIFF" and "Web, small JPEG", say.

- **Save as a preset…** (or *Save as new…*) in the Export tab keeps the settings in use under a new name.
- Choosing a preset sets every setting to it. Change one afterwards and the tab says *Changed since it was chosen*:
  **Save** puts the change into the preset, or *Save as new…* keeps both.
- **Presets…** renames and deletes them. Deleting one leaves the settings in use as they are.

## The queue

Exports run in the background, one at a time, in the order you started them; Halid stays usable meanwhile. Each takes
its frames, their names and the settings when you press Export, so a later change doesn't touch it.

`Ctrl+J` shows the queue: `↑` `↓` choose a job, `Backspace` cancels it (the frames already written stay), `Enter`
shows its folder, and `C` clears the finished ones. A frame that can't be written (a full disk, a folder you can't
write to, a RAW file gone) is reported with the reason, and the others go on. Quitting while an export runs asks
first.
