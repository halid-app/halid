---
default: patch
---

# Undo takes back a run of key presses alone, never the change before it

A key held, or pressed again quickly, is one step to undo. When its first press changed nothing (a step at the end of its range, then back the other way), the presses after it joined the change made before them, so one undo took back both: now they're a step of their own. And in crop mode, Ctrl Z undoes the mode's own straightening only: a change made in the sidebar since stays, and the mode says so.
