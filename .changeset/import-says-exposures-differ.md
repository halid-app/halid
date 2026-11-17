---
default: minor
---

# The import says when a roll was scanned at different exposures

Halid measures every frame against the roll's one film base, so when the camera chose the exposure frame by frame
(aperture priority, program), each frame comes out lighter or darker by its scan, not by the film. The import's
folder step now says so, with the exposures the frames span, before anything is imported. The flat-field guide says
to scan in manual exposure, every frame at the same settings.
