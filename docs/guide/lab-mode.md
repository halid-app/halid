# Lab mode

Lab mode works through a roll the way an operator runs a lab scanner. Every frame starts auto-corrected. You fix
the ones that are off in fixed steps, accept, and move on.

It has two views, and `Z` switches between them:

- **Review** shows the roll as film strips. Go through it here: accept, skip, move on.
- **Edit** shows one frame large, with a sidebar. Every change to a frame happens here.

## Review

| Key | Does |
|---|---|
| `←` `→` | Previous or next frame (`↑` `↓` by strip) |
| `Enter` | Accepts the frame (`Shift+Enter` the whole strip) |
| `Space` | Accepted ⇄ open |
| `X` | Skips a frame, or brings it back |
| `V` | Overview, Strip or Single layout |

Skipped frames stay out of the export and the roll's levels. Halid skips blank frames and fogged leader itself,
marked BLANK or LEADER.

## Correcting a frame

Press `Z` on a frame that's off, then use the Lab steps:

| | Density | Contrast | Saturation | | Cyan | Magenta | Yellow |
|---|---|---|---|---|---|---|---|
| **+** | `W` | `E` | `R` | | `U` | `I` | `O` |
| **−** | `S` | `D` | `F` | | `J` | `K` | `L` |

- **One press is one step.** `Shift` gives four. Step 0 is always the auto result, so the readout shows exactly
  what you changed.
- **The steps work like a lab printer's:** `+D` makes the frame darker, `+C` more cyan. Preferences can turn them
  round.
- **`Enter` accepts and goes to the next frame.** `Backspace` puts the steps back to 0, and `Ctrl+Z` undoes.
- **Something that should be grey?** *Pick neutral…* in the Lab tab sets the colour from it.

On black-and-white rolls only density and contrast apply.

## Same light, same correction

- `=` gives the frame the previous frame's steps.
- `Ctrl+Shift+Enter` gives this frame's steps to every frame not yet accepted or skipped.
- Copy, paste and selecting frames are in [Several frames at once](several-frames.md).

## Seeing it right

- Hold `\` to see the frame **before** your steps.
- `B` changes the background: black, dark grey or mid grey. Black makes photos look lighter than they'll print.
- `P` shows **clipping**: dots where shadows turn pure black, stripes where highlights turn pure white.

Changing an accepted frame opens it again, so *Accepted* always means you signed off on what's there.

Next: [Edit's sidebar](edit.md), or straight to [export](export.md).
