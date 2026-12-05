---
default: patch
---

# Esc in a dialog lets go of a control you reached with Tab before it closes the dialog

In Preferences, Export's settings, the setup library and Welcome, Esc on a control you'd reached with Tab closed the
dialog at once. Now the first Esc lets go of the control and the dialog stays, its own keys working again; a second
Esc closes it. Esc on a button still closes the dialog, as Cancel does, and so does Esc in Preferences when you've
only just opened it.
