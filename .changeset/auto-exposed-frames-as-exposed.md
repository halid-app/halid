---
default: patch
---

# A roll scanned in auto exposure comes out as the film was exposed

When the scanning camera chose each frame's exposure (aperture priority, program), Halid measured every frame against
one film base, so the camera's metering decided how light each frame came out, and it shifted their colour. Now each
frame is measured against the film base at its own exposure, from its EXIF, and comes out as the film was exposed: a
thin negative prints darker, as it would from a scan in manual exposure. Rolls scanned in manual exposure don't
change.
