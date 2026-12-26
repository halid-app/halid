# Your first roll

You've photographed each frame of a negative with your camera. Halid turns that folder of RAW files into photos.

## Before you start

- **One folder per roll, one frame per RAW file.** Halid reads CR2, CR3, NEF, ARW, RAF, ORF, RW2, PEF and DNG
  ([supported cameras](../cameras.md)).
- **Your RAW files stay as they are.** Halid never moves, renames or changes them. Its settings go in a hidden
  `.halid` folder beside them ([where your files are](files.md)).

## Import

Press `Ctrl+I`, or drop the folder on the window. `Enter` goes to the next step, `Backspace` back.

1. **Folder.** Check it's the right roll: you see its frames, the camera and when they were shot. `←` `→` step to
   the folders beside it, `F` picks another.
2. **Roll.** A new roll, or a new scan of a roll you already have. The old scan keeps its edits.
3. **About this roll.** The film stock and the format. Dates, film camera and lens are optional.
4. **Scan setup.** Your light and lens, which side of the film faced the camera, and the
   [flat-field](flat-field.md). Pick the preview that reads the right way round.

Halid then finds each frame, reads the film base and sets the roll's levels. You can start as soon as the first
frames are ready.

**From your second roll on** it's one step: check the folder and press `Enter`.

## If something's different

- **You left the import half-way.** `Ctrl+I` takes you back to it.
- **Halid has worked on the folder before.** It asks first: **Keep its settings**, or **Start over**, which moves
  them to `.halid.previous` and deletes nothing. A folder already in your library opens its roll page instead.
- **The camera chose each frame's exposure.** Halid says so. Import anyway, and scan the next roll in manual
  exposure ([how](flat-field.md#expose-to-just-below-clipping)).
- **There's no flat-field.** The import still works, and the roll shows a *No flat-field* badge.

## Then

The roll opens in **Review**, at its first frame. [Lab mode](lab-mode.md) shows what to do next.
