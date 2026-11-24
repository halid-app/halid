---
default: patch
---

# A new scan setup no longer takes the scans of a deleted setup of the same name

Delete a setup and make another with its name, at import or in the setup library, and the scans made with the deleted
one were counted as the new one's, were asked to take its flat-field and film side, and a whole-scan flip of one of them
changed the new setup's side. Each setup is now its own, whatever its name.
