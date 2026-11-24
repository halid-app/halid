---
default: patch
---

# Zooming in on a frame's corners shows the RAW's own pixels

When you zoom in while placing a frame's corners (`Ctrl+=`), the part of the capture on screen now comes from the
RAW file once the view stops moving. Before, the zoom only enlarged the preview, so the frame's edge was soft just
where a corner goes.
