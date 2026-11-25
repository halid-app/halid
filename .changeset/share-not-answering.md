---
default: patch
---

# A network drive that stops answering no longer holds up all of Halid

With a library on a network drive that's still connected but no longer answering, Halid waited for the drive when it started and whenever you came back to its window, and every key waited with it. It now looks for its rolls' folders in the background, so the rest of Halid keeps working. A roll on that drive still waits for it when you open or edit it.
