# Edit's sidebar

Edit (`Z`) shows the active frame large, with a sidebar on the right: a histogram, five tabs (`1`–`5`), and the
frame panel at the bottom with its state, exposure, a mini strip of the roll, and *Accept*, *Prev*, *Skip* and
*Auto*. `Ctrl+B` hides the sidebar; the Lab keys still work.

A setting marked **ALL** changes every frame of the variant. A dot on a tab says something on it isn't at its
default.

**With the keyboard:** `Tab` moves into the tab's controls and `Shift+Tab` back. `↑` `↓` change the focused control
(`Shift` for bigger steps), `Enter` picks a choice's next option, `Backspace` resets it, and `Esc` goes back to the
picture, where the Lab keys work again.

## 1 · Lab

The six steps ([Lab mode](lab-mode.md)), with *Pick neutral…* and *Reset colour*. Under them, the variant's
[recipe](several-frames.md#recipes), if it has one, and *Save as recipe…*.

## 2 · Base

The film base is the colour of the unexposed film, which Halid takes out. It's sampled for the whole scan from the
rebate between the frames (**Auto**). If that went wrong, choose **Manual**: the eyedropper samples a patch of
unexposed film that you draw. A patch on the picture is refused.

## 3 · Levels

- **Auto levels** set each frame's black and white points. By default the whole roll shares them, so frames shot in
  the same light match. They also find the roll's greys, the walls, roads and clouds, and make them grey, even on a
  roll full of neon signs and warm evening light. Each frame can follow its own instead (*Auto levels from: Each
  frame* on the roll page), and a frame's levels can be **Locked** where they are now.
- **Clipping**, for every frame: how much of the darkest and brightest pixels may turn pure black or white.
  *Show on frame* (`P`) marks them.
- **Fine-tune** moves black and white yourself, on top of auto. It's rarely needed: density and contrast usually do
  it.

## 4 · Frame

Each frame is found on its capture: its four corners, inside the holder and the rebate. A frame Halid was unsure of
says *Check crop*: look at it before you accept it.

- **Crop** (`C`, or *Edit crop*): a box at the format's shape, inside the picture. Arrows move it (`Shift` for more), `Alt+arrow`
  pushes an edge out, `,` and `.` straighten by 0.1°. `Enter` keeps it, `Esc` cancels.
- **Rotate** with `[` and `]`, **flip** with `H`, and **straighten** by up to ±10°.
- **A roll loaded the other way round** from your scan setup reads backwards on every frame. `Shift+H` flips the whole
  scan: the frames you flipped yourself stay as they are, `Ctrl+Z` takes it back, and your setup remembers the side
  for the next roll. Flip a second frame by hand and Halid offers it. The other rolls scanned with that setup ask
  whether to flip too, the next time you open them.
- **Corners:** *Edit corners…* (`Shift+C`) places them by hand, and *Detect frame again* goes back to Halid's. Each corner and
  each side has a handle: `Tab` goes round them, and the arrows move the selected one by a pixel of the capture
  (`Shift` for ten); a side moves straight in or out. `Ctrl =` and `Ctrl −` zoom in on it. The edges Halid found show
  as faint lines: let go of a handle near one and it lines up with it, unless you hold `Alt` (`Option`); `=` and `−`
  step a side out or in to the next one. Where a line is wrong, put the side where it belongs.
- **Use for frames to check:** once a frame's corners are right, this places the roll's other frames marked *Check
  crop* at its size. They stay marked, for you to check; the frames Halid was sure of, and those you placed or
  accepted, keep theirs. Preferences can make it happen whenever you apply corners.
- **Undo while you place them:** in crop and on the corners, `Ctrl+Z` takes back your last drag or run of arrow keys,
  and `Ctrl+Shift+Z` puts it back. `Enter` keeps the result, which `Ctrl+Z` can undo afterwards as one change.
- **Perspective:** Auto squares the frame up from its corners.
- **Crop and rotation to** the selected frames or every frame: see [Several frames at
  once](several-frames.md).

## 5 · Export

The [export settings](export.md), the same for every roll, with *Export this frame…* (`Ctrl+Shift+E`) and *Export
roll…* (`Ctrl+E`).

## Zoom

`Ctrl+=` and `Ctrl+−` zoom, `Ctrl+0` fits and `Ctrl+1` shows 100%, the full resolution. `Alt+arrows` pan. With a
pointer: double-click goes to 100% at that point and back, and a trackpad pinches and pans.
