---
default: minor
---

# Undo right after Enter or X takes back that accept or skip

In Edit, accepting or skipping a frame moves on to the next one, and `Ctrl+Z` then undid a change on the next frame.
Now `Ctrl+Z` right after it takes the decision back on the frame you made it on, and goes back there. A strip's accept
is taken back whole. In Review, `Ctrl+Z` takes back an accept or a skip; other changes are still undone in Edit. Each
undo and redo now says what it took back, and on which frames.
