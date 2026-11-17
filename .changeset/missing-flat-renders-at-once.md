---
default: patch
---

# A scan whose flat-field file is missing shows its pictures without failing first

Opening a scan whose flat-field file had moved or gone showed NOT RENDERED on every frame for a moment, and
`halid convert` warned about the file once for every frame. Now the scan renders without the flat-field from the
start and shows FLAT-FIELD MISSING, and `halid convert` warns once.
