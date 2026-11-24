---
default: patch
---

# Halid opened a second time says it's already open, instead of losing work

Two copies running at once, say after a double-click on Windows, wrote over each other's changes: a roll imported in
one could vanish from the library when the other saved. A second copy now says Halid is already open, and changes
nothing. `halid convert --save` likewise stops while Halid is open, rather than have the app write over what it saved.
