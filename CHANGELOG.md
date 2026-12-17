# Changelog

What changes in each release of Halid, newest first. Versions follow [Semantic Versioning](https://semver.org/); until
1.0, a minor version may change how things work.

Each release's notes are written with the changes themselves, as change files in `.changeset/`, and gathered here by
[Knope](https://knope.tech) when the release is prepared ([CONTRIBUTING.md](CONTRIBUTING.md#the-changelog)).

## 0.1.3 (2026-12-17)

### Features

#### Halid tells you when an update is ready, while you work

With *Check for updates* on, Halid also looks while it's open, still at most once a day. It downloads a new release in the background, then a small note at the bottom right says it's ready to install, with what's new in it. The note stays until you answer it and never takes a key meant for your work. Nothing installs until you say so, and never during an export.

## 0.1.2 (2026-12-16)

### Features

#### Halid says when a roll was scanned too bright for its film base

When the unexposed film edge clips in the RAW files, Review and Edit say BASE CLIPS, with how many frames and what to do. Those frames take their film base from that edge as it reads, not from the shadows of the picture.

### Fixes

#### Crops stay square on rolls whose frames bend at one end

Some compact cameras, such as the Olympus mju-iii, expose frames whose end runs straight most of the way and then bends out. Halid used to lean that side of every crop on the roll to follow it, which cut a wedge off one corner and, with perspective on Auto, slanted the picture. Now that side lies square to the others: the picture keeps its shape, and only the bent sliver is left out.

#### A roll shot at night no longer comes out blue

A roll with too few greys for Halid to read its colour from, such as one shot at night, takes it from your other rolls of the same film stock scanned with the same setup. A roll counts once it has been opened in this version. Before, its brightest lamps set the colour, and the whole roll came out blue. The roll keeps the colour it took, so it looks the same on another computer.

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
