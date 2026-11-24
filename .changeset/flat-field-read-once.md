---
default: patch
---

# On a network drive, opening Halid no longer reads each flat-field file again

Halid checks how a flat-field file is exposed once, and remembers the answer until the file changes. Before, it read
the whole file again each time Halid started, which on a slow network drive took as long as a RAW file.
