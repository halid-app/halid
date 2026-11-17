---
default: patch
---

# A crop to a line in the picture, just inside the frame's edge, no longer passes without a check

When a straight line in the picture, a wall's joint say, ran beside a frame's edge and looked as clear, frame
detection could crop to the line, cutting off the picture beyond it, and not ask you to check. It now prefers the
edge with unexposed film outside it, and asks when it still can't tell.
