---
default: patch
---

# Frames look sharp in every view, pixel for pixel on high-resolution screens

Review, Edit's crop and corners modes, and the base eyedropper showed frames from previews smaller than the screen,
stretched to fit, and Edit's fit could be a pixel off. Each now shows its frame at exactly the pixels it covers on
screen, made from the RAW file when the previews have too few, and sent to the window without losing any detail.
Thumbnails in the library and on the roll page are larger and sharper too. Exported files don't change.
