---
default: patch
---

# A roll open in Halid no longer moves into a folder of another roll's RAW files

When another drive of the same name was plugged in while Halid was open, or a folder of another roll took the roll's
folder's place, Halid could take that folder for the roll's own: it saved the roll's settings there and matched its
frames to the other roll's files by their names. It now does that only when the folder holds the roll's own RAW files,
told by their names, sizes and capture times. Otherwise the roll shows as offline, and nothing in that folder changes.
"Locate…" makes the same check.
