---
default: patch
---

# An import that can't go ahead no longer moves a folder's settings aside first

Starting a folder over at import, into a roll that has since gone, with a recipe since deleted, or with only the
flat-field in it, moved its settings aside to `.halid.previous` and then imported nothing. Now Halid checks first,
and the settings stay where they were.
