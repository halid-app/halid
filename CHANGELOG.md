# Changelog

What changes in each release of Halid, newest first. Versions follow [Semantic Versioning](https://semver.org/); until
1.0, a minor version may change how things work.

Each release's notes are written with the changes themselves, as change files in `.changeset/`, and gathered here by
[Knope](https://knope.tech) when the release is prepared ([CONTRIBUTING.md](CONTRIBUTING.md#the-changelog)).

## 0.1.1 (2026-12-15)

### Fixes

#### Halid opens on Macs with Apple silicon

0.1.0 stopped at launch on them, with "Halid cannot be opened because of a problem".

## 0.1.0 (2026-12-12)

The first public beta of Halid: your camera scans of colour and black-and-white negatives, turned into finished photos,
a whole roll at a time.

- **A whole roll at once.** Halid takes out the film's orange mask, inverts the colours and sets the levels from every
  frame together, so the roll looks like one roll.
- **Corrections like a lab.** Darker or lighter; more cyan, magenta or yellow; more or less contrast. Each in fixed
  steps from the automatic result, and carried to the next frame or the rest of the roll.
- **From the keyboard.** Every action has a key, and you can change any of them. `?` shows the keys that work where you
  are.
- **Even corners** from one shot of the light alone, the flat-field.
- **Export** as 16-bit TIFF or JPEG, with the colour profile, the scan date and the roll's film, camera and dates.
- **Your files stay yours.** Halid never changes a RAW file: a roll's settings live in a hidden folder beside it. No
  account, no cloud.

macOS 13 or later, Windows 10 and 11, and Linux (x86-64). The first launch needs one extra click on macOS and Windows:
see [Install](README.md#install). Slide film isn't supported yet.
