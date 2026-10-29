# Keys

Halid is made to be used from the keyboard. Every action has a key, and the keys work by **position**, not by
letter, so the correction block sits in the same place on QWERTY, AZERTY and QWERTZ keyboards.

- `?` shows the keys: those that work where you are first, then the rest. Type `/` in it to search by action or by
  key.
- `:` or `Ctrl+K` opens the **command palette**: every command that applies where you are, found by typing part of
  its name, with its key. It also reaches what has no key, such as *Locate…*, the scan setups or the recipes.
- `F1` opens Help.
- Every page ends in a line of key hints; each can be clicked.

## The two presets

**Letters** (the default) puts tone under the left hand and colour under the right:

| | Density | Contrast | Saturation | | Cyan | Magenta | Yellow |
|---|---|---|---|---|---|---|---|
| **+** | `W` | `E` | `R` | | `U` | `I` | `O` |
| **−** | `S` | `D` | `F` | | `J` | `K` | `L` |

**Numpad** puts every step on the keypad, like a correction keypad, for one hand:

| | Density | Cyan | Magenta | Yellow | Contrast | Saturation |
|---|---|---|---|---|---|---|
| **+** | `Num 7` | `Num 8` | `Num 9` | `Num +` | `Num *` | `Num .` |
| **−** | `Num 4` | `Num 5` | `Num 6` | `Num −` | `Num /` | `Num 0` |

`Num Enter` accepts; the other keys are as in Letters. Choose the preset in Preferences (`Ctrl+,`) or in the welcome.
`Shift` with a step key gives a bigger step: ×4, or ×2, ×8 or ×10 as Preferences sets.

## The keys you'll use most

| Key | Does | Where |
|---|---|---|
| `Enter` | Accepts the frame | Review, Edit |
| `X` | Skips or unskips it | Review, Edit |
| `←` `→` | The previous or next frame | Review, Edit |
| `↑` `↓` | The previous or next strip | Review |
| `Z` | Review ⇄ Edit | Review, Edit |
| `=` | The previous frame's steps | Review, Edit |
| `Ctrl+Shift+Enter` | This frame's steps on every later frame not accepted yet | Review, Edit |
| `Backspace` | The frame's steps back to 0 | Review, Edit |
| `Ctrl+Z`, `Ctrl+Shift+Z` | Undo, redo | everywhere |
| `\` (hold) | Before | Review, Edit |
| `C` | Crop | Edit |
| `Ctrl+I` | Import | Library, roll page |
| `Ctrl+E` | Export | everywhere |
| `Ctrl+J` | The export queue | everywhere |
| `Esc` | Leaves a field, closes a dialog, or goes back | everywhere |
| `Ctrl+[` | Up a level: Edit, Review, the roll page, the library | everywhere |

`?` in the app has the rest. [SPEC.md §7.4](../../SPEC.md#74-full-default-map) is the full map.

## Changing a key

*Change keys…*, in Preferences under *Correction keys*, lists every action. Choose one, press `Enter`, then press the new key. A key
another action already has where this one works is refused, with that action's name. `Backspace` takes an action
back to the preset's key, and you can export your keys to a file and import them on another machine. Your changes
are kept per preset.
