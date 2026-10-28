---
default: minor
---

# Halid's first public beta

Everything below is new: this is Halid's first release.

**Converting**

- Camera scans of C-41 and B&W negatives, from CR2, CR3, NEF, ARW, RAF (Bayer and X-Trans), ORF, RW2, PEF and DNG
  files ([supported cameras](docs/cameras.md)).
- The film base sampled from the rebate, a per-channel inversion, and roll-wide auto levels, so a roll converts
  consistently. Each frame can follow its own levels instead, or lock them.
- Flat-field correction from a scan setup, checked for exposure and fit, with a guide to shooting one.
- Frames found on their captures, with crop, straighten, quarter turns, flip, perspective from the corners, and lens
  distortion.
- Blank frames and fogged leader skipped by the analysis.

**Lab mode**

- Review, the roll as film strips in three layouts, and Edit, one frame large with its sidebar.
- Density, cyan, magenta, yellow, contrast and saturation in fixed steps from the auto result, with the lab sign
  convention (or the other way round), a Letters and a Numpad preset, and coarse steps.
- Accept, skip, carry the previous frame's steps over, or give a frame's steps to the rest of the roll; per-frame
  undo.
- Pick neutral, the base eyedropper, clipping warnings, before and after, the surround, zoom to 400%.
- Copy and paste settings, several frames selected at once, and crop and rotation to the selection or the roll.
- Recipes: a standing correction carried from roll to roll.

**The library**

- Rolls, scans and variants, with a pick per roll; strips and binder-sleeve views; sorting, filters and search.
- Roll details with a stock catalog, custom stocks, and the cameras and lenses of earlier rolls offered.
- Scans on drives that come and go, relinking moved folders, and RAW files renamed outside the app found again.
- Settings saved beside the RAWs in a hidden `.halid` folder, each save keeping the last as a backup, and never
  written over when they can't be read.

**Export**

- 16-bit TIFF and 8-bit JPEG, in sRGB, Adobe RGB or ProPhoto with the profile embedded; greyscale for B&W.
- Each file carries the scanning camera and when the frame was scanned (EXIF), and the roll's stock, dates, film
  camera, lens and notes (XMP), so photo apps file and find it; or nothing, if you turn it off.
- Full size or a long edge, file names from a template, beside the RAWs or in a folder you choose, and nothing
  overwritten unless you say so.
- Export presets, an export guard for frames not accepted yet, and a background queue.
- The `halid` command line tool converts a roll as the app does.

**The app**

- Keyboard first: the shortcut sheet by context, a command palette with every command, and any key rebound, with key
  maps exported and imported.
- A high-contrast theme, UI scaling from 100% to 200%, and a window that fits 1366×768.
- A first-run welcome, Help, the flat-field guide in the app, a local log, and *Report a problem*.
- GPU previews with a CPU fallback.
- Updates, only if you ask: the welcome asks, *Preferences → Check for updates* changes it, and *Help → Check for updates…* looks now.
  An update shows what's new in it, and *Help → What's new* has every release.
- macOS, Windows and Linux. On a Mac, `install.sh` downloads Halid, checks it's Halid's and installs it. The app is
  signed with Halid's own certificate, not notarized, so a dmg downloaded in a browser needs *Open Anyway* once.
