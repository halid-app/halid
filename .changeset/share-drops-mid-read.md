---
default: patch
---

# Halid no longer quits when a network drive drops while it reads a RAW file

The frame it was reading says it can't be read, and the rest go on. Before, the whole app closed without a word, with
any import or export under way.
