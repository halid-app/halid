---
default: patch
---

# A scan started over keeps its frames in the order it was imported in

When the camera's file counter wrapped during a roll (`DSC_9999`, then `DSC_0001`), *Start over* put the frames in
file name order, not in the order they were shot, as the import does.
