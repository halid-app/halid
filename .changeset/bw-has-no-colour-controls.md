---
default: patch
---

# Editing a black-and-white roll shows only density and contrast

Edit's Lab tab used to show a B&W roll's colour and saturation steps, greyed out, with Pick neutral and Reset colour.
They did nothing to a grey picture, so they're gone: the tab shows D and K. The colour keys still do nothing there, and
the status line now says why: a B&W roll has no colour. A roll switched from colour to B&W keeps its frames' colour
steps unused, and gets them back if it goes back to colour.
