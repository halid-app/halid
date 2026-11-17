---
default: patch
---

# The shortcut sheet never splits a key across two lines

On the shortcut sheet (`?`), a row with more than one key, such as Undo / redo, could break a key's caps onto two
lines, so ⌘⇧Z read as ⌘⇧ and a lone Z. Each key now stays whole, with "/" between a row's keys, and a key that
doesn't fit beside the others moves to the next line.
