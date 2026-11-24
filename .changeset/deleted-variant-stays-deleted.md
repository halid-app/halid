---
default: patch
---

# A deleted variant no longer comes back after a restart

A variant deleted while its roll was offline, or in a folder Halid can't write to, looked deleted but came back the next
time Halid started. An offline roll's variants now can't be deleted until it's back, and a variant whose file can't be
deleted stays, with a message saying why.
