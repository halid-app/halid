---
default: patch
---

# Exported TIFFs follow the TIFF standard's layout, for apps that check it strictly

Some exported TIFFs put their metadata at odd byte positions, which the TIFF 6.0 standard doesn't allow. The apps
tried so far opened them anyway, but a strict one might not. The pictures and their metadata are unchanged.
