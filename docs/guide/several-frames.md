# Several frames at once

## Copy and paste

`Ctrl+C` copies the active frame's settings, in Review or Edit, and `Ctrl+V` pastes them on the active frame, in
Edit: the Lab steps, the levels, and the straighten, rotation and flip. The crop and the frame's corners never go: each frame sits in its own
place on the film. `Ctrl+Shift+V` chooses what goes (`1`–`3` toggle the groups), and the next `Ctrl+V` remembers it.

## Selecting frames

In Review, `Shift+←` `→` extend the selection from the active frame by a frame, `Shift+↑` `↓` by a strip, and
`Shift+Home` `End` to the roll's first or last frame. The selected frames are underlined on the film's edge, and the
bar says how many. A move without `Shift`, or `Esc`, leaves one frame selected.

With several selected, **Export** offers *These N frames*. Press `Z`, and Edit keeps the selection: its frame panel
says how many. There:

- a **paste** goes to every one of them;
- **Sync selection** (in the command palette, `Ctrl+K`) gives them the active frame's settings, as a paste would,
  leaving what you copied alone;
- the **Frame** tab offers *Crop and rotation to: The N selected*, or to every frame. The crop lands on each
  frame's own picture, and each frame keeps its own corners.

Each of these is one change: `Ctrl+Z`, on any of those frames, takes it back from all of them.

## Recipes

Some corrections belong to your rig, not to a frame: a light that runs a little magenta, a stock you always print a
little darker. A **recipe** keeps such a correction, as Lab steps, and carries it from roll to roll.

- **Make one** from a frame: correct it, then *Save as recipe…* in the Lab tab, or *Save steps as a recipe…* in the
  command palette. Name it, and press `Enter`.
- **Use it** on a roll: choose it at import, or in Edit's Lab tab, under the steps. At import, the recipe you last
  used with that stock is chosen for you. The roll page shows it.
- **It sits under every frame's own steps.** A roll with a recipe starts there, and every frame still reads step 0,
  so the readout still shows only what you changed on that frame. The header names the recipe.
- **A roll keeps its own copy.** Changing or deleting the recipe later doesn't change a roll that used it. To give a
  roll the recipe's new steps, choose it again in the Lab tab.
- **Recipes** (in the command palette) lists them: `Enter` edits a name, `T` gives the chosen one the frame on show's
  steps, and `Backspace`, pressed twice, deletes it.

On B&W rolls only a recipe's density and contrast apply.
