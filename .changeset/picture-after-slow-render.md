---
default: patch
---

# A frame that was slow to render shows its picture once it's ready

When Halid was busy, a frame whose picture wasn't ready within a few seconds could stay blank until the roll was
opened again. Now its picture shows as soon as its render is done.
