---
default: patch
---

# A roll on a network drive shows its pictures without waiting for its flat-field

Opening a roll read its flat-field file over again on almost every processor core before any picture showed, which
took minutes on a slow network drive. Now a roll whose previews are saved shows them without reading it, the
flat-field is read once, and opening a roll takes much less memory.
