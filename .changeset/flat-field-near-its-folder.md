---
default: patch
---

# A roll opened on another computer finds its flat-field in a folder near it

A roll imported on one computer, with its flat-field in another folder on the same shared drive, showed
FLAT-FIELD MISSING on a computer that mounts the drive somewhere else (`Z:` on Windows, `/Volumes/…` on a Mac),
until you used Locate…. Halid now also looks for it in the folders near the scan's, by the folder names both paths
share, such as a flat-field in `negatives/1` for a scan in `negatives/2`. It looks nowhere else: a flat-field it
can't find there still asks to be located.
