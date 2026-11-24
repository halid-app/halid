---
default: patch
---

# Holding a key or dragging a corner in Edit works out the roll again once you stop, not at every step

A change to one frame's straightening, perspective, crop or corners makes Halid work out the roll's levels again,
and draw every frame again with them. While a key was held or a corner dragged, it did that at every step. It now
does it once the change stops, and the frame you're changing is drawn at each step meanwhile.
