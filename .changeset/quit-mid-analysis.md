---
default: patch
---

# Quitting while a roll is being analysed no longer waits for it to read every frame

Halid finishes the frames it's reading and quits. On a slow network drive it could stay open for minutes after its window closed.
