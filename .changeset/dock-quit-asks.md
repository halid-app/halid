---
default: patch
---

# On macOS, quitting from the Dock while an export runs asks first

Quitting from the Dock, logging out or shutting down, and the install script's quit stopped an export under way
without a word. They now ask first, as Halid's own Quit does.
