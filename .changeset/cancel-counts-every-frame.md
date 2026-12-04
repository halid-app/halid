---
default: patch
---

# A cancelled export counts every frame it left in the folder

Cancelled while it was busy, an export could finish one more frame without counting it: its note said "the 5 frames
already written stay" with 6 in the folder, and *Export the 31 not written* would have exported that frame again.
