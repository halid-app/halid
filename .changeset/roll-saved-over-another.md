---
default: patch
---

# A roll open in Halid no longer saves over another roll that took its folder's place

When another drive of the same name was plugged in while Halid was open, or two rolls' folders swapped names in the
Finder, a roll Halid had already opened could save its corrections over the other roll's settings. The roll now goes
offline instead, keeps its changes, and nothing in that folder changes. "Locate…" finds its folder and saves them
there.
