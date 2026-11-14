---
default: patch
---

# A flat-field in a scan's folder goes with the folder, to another computer too

A scan saved on one computer and opened on another kept the path its flat-field had on the first, so it showed
FLAT-FIELD MISSING until you used Locate…, even with the flat-field in the scan's own folder. Halid now keeps a
flat-field inside the folder by its name there, and finds it wherever the folder is: moved, or on a shared drive
that another computer mounts somewhere else. Scans saved before this find a flat-field beside their RAW files by
its name, also when the path was written on Windows and the scan is opened on a Mac.

A RAW file or flat-field that isn't there now says so, rather than that it isn't a RAW file Halid reads. `halid
convert` says when it can't read a scan's flat-field, and converts without it, as the app does.
