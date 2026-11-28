# Your first roll

## What Halid expects

A **scan** is one folder of RAW files, **one frame per file**: you photographed each frame of the negative with a
digital camera. Halid reads CR2, CR3, NEF, ARW, RAF (Bayer and X-Trans), ORF, RW2, PEF and DNG; [supported
cameras](../cameras.md) has the details and the known gaps.

Halid never moves, renames or changes your RAW files. It keeps its settings for a scan in a hidden `.halid` folder
beside them ([where your files are](files.md)).

## Import

Press `Ctrl+I`, or drop the folder on the window. The import has four steps; `Enter` goes on to the
next, from a text field too, and `Backspace` back. The bar at the bottom shows each step's keys. Left half-way, the
import waits as it was: `Ctrl+I` takes you back to it.

1. **Folder.** Halid shows what the folder holds before it imports anything: each file's thumbnail, the negative as
   your camera saw it, how many RAW files, the camera, when they were captured, and whether one of them looks like a
   flat-field. It reads each file first: on a large roll or a slow drive, the folder's path says how far it has got.
   Not the roll you meant? `←` and `→` step to the folders beside it, their frames showing as you go, and
   `F` chooses another folder: the picker opens beside the one you chose.
   If the camera scanned the frames at different exposures, as it does when it chooses them, the step says so: Halid
   follows each frame's exposure, but only to about a tenth of a stop. You can import it anyway; for the next roll,
   scan in manual exposure ([how](flat-field.md#expose-to-just-below-clipping)).
   A folder Halid has worked on before already has its settings in `.halid`. The step says whose, and `Enter` asks
   what to do with them before anything changes, naming the roll and when its settings were last saved: **Keep its
   settings** brings its roll back as it was, and skips the other steps; **Start over** (`S`) goes on through them,
   and moves the settings aside to `.halid.previous`, deleting nothing, when the import starts; the roll page can
   bring them back. `Esc` leaves everything as it was. A folder that's already in your library isn't imported again:
   the question offers its roll page, or a new variant from auto (`N`) to start its frames over.
2. **Roll.** A **new roll**, or **a new scan of a roll** you already have: a re-scan with a better setup keeps the
   old scan and its edits beside it.
3. **About this roll.** The **film stock**, from the catalog or typed as a custom one; it sets the film type, C-41
   or B&W. The **format**, which sets how the frames are cut into strips and the crop's shape: it starts as your last
   roll's, and says so until you choose one. The **shot dates**, **film camera** and **film lens** are optional: the
   camera and lens fields offer the ones on your other rolls. The **scan date** comes from the files. Type dates as
   `22 Sep 2026`: one Halid can't read says so, and the import waits until it can. If you keep [recipes](several-frames.md#recipes), choose one here: the one you
   last used with this stock is chosen for you.
4. **Scan setup.** The setup is your rig: the light, the lens, which side of the film faces the camera, and its
   **flat-field**. Say which side faced the camera: the shiny base side, or the matte emulsion side, whose frames
   Halid flips back. A frame of the roll shows as it will come out from each, so pick the one that reads the right way
   round; `S` picks the other. Halid remembers it for the setup. The flat-field is a shot of just the light through
   the lens: Halid divides every frame by it, which evens out the corners. Choose the flat Halid found in the folder,
   another file, or none. Its picture shows beside them, so you can see it's bare light and not a frame of the roll.
   If the flat looks wrong (clipped, or from another camera), the step says what the import would do with it, beside
   *Choose another file…* and *Import without one*.
   Without one the import still goes ahead, and the roll shows a *No flat-field* badge;
   [how to shoot a flat-field](flat-field.md) says why it helps. The last setup you used is chosen to start with, and
   *Manage setups…* keeps your setups, their flat-fields, lens distortion and whether the captures are mirrored.
   Beside *Start import*, a line says what it will import.

From your second roll on, with a setup in your library, the folder step holds the whole import: once the folder
is read, the roll's details sit under its frames and your setup on one line, so `Enter` imports it there. `U` changes
the setup, on its own step, and `S` picks the film's other side.

Then Halid reads the frames. The camera's own previews show at once. It finds each frame on its capture, samples the
film base from the unexposed rebate, sets the roll's levels, and renders the converted frames. You can start as soon
as the first ones are ready.

## Then

The roll opens in **Review**, at its first frame: [Lab mode](lab-mode.md) goes on from there.
