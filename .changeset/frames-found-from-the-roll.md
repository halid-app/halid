---
default: patch
---

# Frames are found from the whole roll, so hidden and fogged edges no longer throw the crop off

Halid now works out the roll's frame size and where its frames sit from every capture together, then places each
frame in that. A frame whose edge is under the holder, in a fogged gap between frames or lost in a dark picture is
placed by the roll instead of by a line in its picture, and frames shot tight with their holes in view are cropped
right far more often. Halid is now only sure of a crop when the capture's own edges
agree with the roll; a frame placed by one edge alone is marked CHECK CROP. A crop's sides now stop where the picture
starts: no sliver of rebate past a holder's lip, no dark line from the holder's edge and no corner of the holder,
however soft or ragged the holder's edge is. On a roll scanned a
little askew in an older holder, Halid now finds the frames' own edges inside the holder's window, and places a thin
frame by where the roll's other frames sit in the holder.
