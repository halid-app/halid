# Lab mode

Lab mode is how Halid works through a roll, the way an operator works a lab scanner: every frame starts
auto-corrected, you correct the ones that are off in fixed steps, accept, and move on. It has two views of the open
scan, and `Z` switches between them.

- **Review** shows the roll as film strips, cut as you would cut the negatives for a sleeve. You go through the
  roll here: accept, skip, and move. Review doesn't change a frame: a key that would says to press `Z`.
- **Edit** shows the active frame as large as the window allows, with a sidebar. Every change to a frame is made
  here: its corrections, carrying steps over, pasting, and undo.

The active frame is marked on the film's edge, beside its frame number. The header shows the roll and how many
frames are accepted.

## Review

- `←` `→` (or `h` `l`) move by frame. `↑` `↓` (or `k` `j`) move by strip.
- `V` cycles the layouts: **Overview** (every strip), **Strip** (a few frames, large) and **Single** (one frame).
- `Enter` accepts the active frame, and it stays in view. `Space` toggles it between accepted and open.
  `Shift+Enter` accepts the whole strip and moves to the next.
- `X` skips a frame (a blank, fogged leader, a duplicate) and unskips it. Skipped frames stay out of the export and
  out of the roll's levels. Halid skips blank frames and fogged leader itself: their badge reads BLANK or LEADER, and
  `X` brings one back.
- Each frame's caption shows its state (*Auto*, *Corrected*, *Accepted* or *Skipped*), its exposure, and its
  corrections, such as `D+2 M−1`.
- The bar at the bottom has the active frame's histogram and an exposure verdict ("Looks bright · +0.8 EV"), and a
  mini strip of the whole roll.

## Edit and the Lab steps

Press `Z` on a frame that's off. The correction keys, in the default **Letters** preset:

| | Density | Contrast | Saturation | | Cyan | Magenta | Yellow |
|---|---|---|---|---|---|---|---|
| **+** | `W` | `E` | `R` | | `U` | `I` | `O` |
| **−** | `S` | `D` | `F` | | `J` | `K` | `L` |

- Each press is one step from the auto result; hold `Shift` for four. Holding a key repeats it.
- **Step 0 is always "as auto-corrected"**, so the readout shows exactly what you changed on that frame.
- The steps work like a lab printer's: `+D` makes the frame **darker**, `+C` **more cyan**, and so on. Preferences can
  turn density, or the colours, the other way round.
- A density step moves mid-grey by the same amount on every frame, whatever is in it, and never shifts the colour.
- On B&W rolls only density and contrast apply.
- **Pick neutral…** (in the Lab tab) sets the colour steps from a patch that should be grey: draw a box over it and
  press `Enter`.
- `Enter` accepts the frame and goes on to the next; `X` skips it and goes on too.
- `Backspace` takes the frame's steps back to 0, and `Ctrl+Backspace` every correction of its own but the
  geometry.
- `Ctrl+Z` and `Ctrl+Shift+Z` undo and redo, frame by frame: each frame has its own history. A strip you
  accepted in Review is undone here too, from any of its frames.

Changing a frame you'd accepted opens it again (*Corrected*), so *Accepted* always means you signed off on exactly
what's there. A change to the whole roll, such as the film type or the base, renders every frame again and leaves
their states alone.

## Carrying steps over

Runs of the same scene or light usually need the same correction. In Edit:

- `=` gives the active frame the **previous** frame's steps.
- `Ctrl+Shift+Enter` gives the active frame's steps to **every other frame that isn't accepted or skipped yet**, before it or after.
- Copy and paste, and selecting several frames, are in [Several frames at once](several-frames.md).

## Seeing it right

- Hold `\` to see **before**: the auto result, or the plain inversion (Preferences chooses which).
- `B` cycles the **surround**, the background behind the photos: black, dark grey or mid grey. Black makes photos
  look lighter and flatter than they will print.
- In Edit, `P` shows **clipping**: dots where shadows turn pure black, stripes where highlights turn pure white.

Next: [Edit's sidebar](edit.md), or straight to [export](export.md).
