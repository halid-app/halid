---
default: patch
---

# Keys on a roll kept on a network share no longer wait for its folder

Each key on an open roll waited while Halid looked for the roll's folder, which on a network share is a trip over the
network, and on a share that stopped answering, a long wait. Halid now looks right after the key instead. A roll whose
folder has gone still shows as offline, and a change made just before then is saved once its folder is back.
