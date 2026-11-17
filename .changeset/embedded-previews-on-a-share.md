---
default: patch
---

# On a network drive, a roll's camera previews and its analysis start sooner

Before it reads a roll, Halid checks which of its frames it has read before. It checked them one after another, and
the camera's previews waited until it was done, which on a slow network drive could take many seconds. It now checks
them all at once.
