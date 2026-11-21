---
default: patch
---

# Frames are found from the whole roll: every frame of a roll gets the same crop, placed on its own edges

One camera exposed every frame of a roll, so its frames are all the same size and shape. Halid now measures that
frame from the whole roll and places it on each capture by the edges that capture shows. A frame whose edge is under
the holder, in a fogged gap between frames or lost in a dark picture is placed by its other edges, and a line in the
picture can no longer be taken for an edge. The frame Halid finds sits a few pixels inside the picture's edge all
round.

Halid is sure of a crop only when the capture's own edges hold the frame in place both ways, on a roll whose frame
it could measure; every other frame is marked CHECK CROP. A roll photographed in two goes, with the camera moved in
between, gets a frame size for each. No crop holds the holder or its lip where they reach in over a side.
