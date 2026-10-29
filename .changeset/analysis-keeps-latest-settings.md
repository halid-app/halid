---
default: patch
---

# A roll's film base and levels always follow its latest settings

A change made while the roll was still being analysed, such as a new film type, a straightened frame or a new
flat-field, could leave the base, the roll levels and the skipped blank frames of the settings before it. `halid
convert` could then write different files from one run to the next.
