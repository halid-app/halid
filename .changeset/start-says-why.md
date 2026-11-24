---
default: patch
---

# Halid says why when it can't start, instead of closing at once

When one of its own files can't be read, such as preferences saved by a newer version after going back to an older
one, or a settings file edited by hand and broken, the window now names the file and says what to do. Nothing is
changed. Before, the app closed at launch without a word.
