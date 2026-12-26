# Export

`Ctrl+E` exports the roll. `Ctrl+Shift+E` exports the frame on show, or the frames you selected.

## What goes

- **Export accepted** (`Enter`): the frames you accepted.
- **Export all** (`A`): every frame, skipped ones too.

Exports run in the background, one at a time, and Halid stays usable. `Ctrl+J` shows the queue.

## The settings

Your export settings apply to every roll. Change them in Edit's **Export** tab (`5`), or under *Settings* (`S`)
when you export.

| Setting | Choices |
|---|---|
| **Format** | 16-bit TIFF for further editing (the default), or 8-bit JPEG to share |
| **Colour space** | Adobe RGB for print (the default), sRGB for the web and phones, ProPhoto for every colour |
| **Size** | Full resolution, or a long edge you choose. Halid never enlarges |
| **File name** | `{original}`, the RAW file's name, by default. Type `{` for the others, such as `{roll}` and `{frame}` |
| **Where** | An `export` folder beside the RAW files (the default), or a folder you choose |
| **If a file exists** | **Keep both** (the default), **Skip** or **Replace**. Nothing is overwritten unless you say so |

Black-and-white rolls are written as greyscale files.

**Presets** save a set of settings under a name, such as "Archive, TIFF" or "Web, small JPEG". *Save as a preset…*
is in the Export tab.

## Metadata

Each file carries its details inside it, so photo apps can file and search it.

- **The scanning camera's details** (EXIF): make, model, lens, and when the frame was scanned. Apple Photos,
  Lightroom and Google Photos file the roll on the day you scanned it. No serial number, owner or location is
  written.
- **The roll's details** (XMP): film stock, also as a keyword, so you can search for "Portra 400". Also the format,
  shot dates, film camera and lens, and your notes. Lightroom, Capture One, darktable and digiKam show them.

Turn **Metadata** off and a file carries only its pixels and colour profile.
