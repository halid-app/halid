---
default: patch
---

# On Windows, a scan's settings stay in its folder when another program has a file open

When a virus scanner or the search indexer had one of a scan's settings files open just as Halid saved it, Windows
refused the save and Halid took the folder for a read-only one: that save went to Halid's own data folder instead. The
settings still came back on this computer, but the scan's folder kept the older ones until a later save reached it.
Halid now tries again for a moment first.
