---
default: patch
---

# Edit's Export tab keeps up with the keys on a network share

On a scan kept on a network share, moving between frames or typing a file name on the Export tab no longer waits for a test write in the export folder. Halid checks whether a folder can be written to once, in the background, and the tab says *read-only drive* when that check comes back. An export still checks its folder before it starts.
