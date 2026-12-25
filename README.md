<div align="center">

<img src="app/icons/128x128@2x.png" width="112" alt="">

# Halid

**Your camera scans of film, turned into finished photos. A whole roll at a time.**

[![Public beta](https://img.shields.io/badge/public%20beta-download-e8965c)](https://github.com/halid-app/halid/releases/latest)
![macOS, Windows and Linux](https://img.shields.io/badge/macOS%20%C2%B7%20Windows%20%C2%B7%20Linux-555)
[![Free and open source](https://img.shields.io/badge/free%20%26%20open%20source-MIT%20or%20Apache--2.0-3c7d8f)](#license)

[**Download**](#install) · [How it works](#how-it-works) · [User guide](docs/guide/README.md) · [What's new](CHANGELOG.md)

<!--
  Screenshot slot (hero): Review, a whole colour roll as film strips, the window about 1600 × 1000.
  Save it as docs/images/review.png (PNG, 2× for sharpness) and put here:
  <img src="docs/images/review.png" width="880" alt="Halid showing a roll of colour negatives, converted, as film strips">
-->

</div>

You shot a roll of film and photographed the negatives with your digital camera. Now you have a folder of orange,
back-to-front RAW files, and getting good colour out of each one is an evening's work.

**Halid does the whole roll at once.** It takes out the film's orange mask, inverts the colours and evens out the
light, so every frame starts out corrected and the roll looks like one roll. Then you go through it the way a photo
lab's operator does: a key for lighter or darker, a key for a touch more magenta, a key to accept. Then export.

<table>
<tr>
<td width="50%" valign="top">

### A whole roll, consistent

Halid reads the film's orange mask from the edge of the film and sets the levels from every frame together. Frames
shot in the same light come out matching, not each with a cast of its own.

</td>
<td width="50%" valign="top">

### Corrections like a lab

Lighter or darker; more cyan, magenta or yellow; more or less contrast. Each in fixed steps from the automatic result,
so you always know exactly what you changed, and can carry it to the next frame or the rest of the roll.

</td>
</tr>
<tr>
<td valign="top">

### Hands on the keyboard

Every action has a key, and a frame that already looks right takes one press. `?` shows the keys that work where you
are, and you can change any of them.

</td>
<td valign="top">

### Ready for your photo library

16-bit TIFF or JPEG with the colour profile embedded. Each file carries when it was scanned and the roll's film,
camera and dates, so Apple Photos, Lightroom and the rest file it and find it.

</td>
</tr>
<tr>
<td valign="top">

### Your files stay yours

Halid never moves, renames or changes a RAW file. A roll's settings live in a hidden folder next to it, so they travel
with the folder, to another drive or another computer.

</td>
<td valign="top">

### Private by design

No account, no cloud, no tracking. Halid works offline, and only looks for updates if you say yes
([privacy](docs/privacy.md)).

</td>
</tr>
</table>

<!--
  Screenshot slots: Edit (one frame large, with its sidebar) and the library (rolls as strips or binder sleeves),
  side by side here, as docs/images/edit.png and docs/images/library.png:
  <p align="center"><img src="docs/images/edit.png" width="430" alt="Editing one frame"> <img src="docs/images/library.png" width="430" alt="The library of rolls"></p>
-->

## How it works

1. **Photograph your negatives** with a digital camera and a macro lens, over an even light. One extra shot of the
   light alone, the *flat-field*, evens out the corners; the [flat-field guide](docs/guide/flat-field.md) shows how.
2. **Import the folder** (`Ctrl+I`, or drop it on the window), and say what film it was.
3. **Go through the roll.** `Enter` accepts a frame. `W` and `S` make it darker or lighter; `U` `J`, `I` `K` and `O` `L`
   add or take away cyan, magenta and yellow.
4. **Export** (`Ctrl+E`), into a folder next to the RAW files or one you choose.

Halid converts **colour and black-and-white negatives**, from the RAW files of Canon, Nikon, Sony, Fujifilm, Olympus,
Panasonic, Pentax and DNG cameras ([is my camera supported?](docs/cameras.md)). Slide film isn't supported yet.

The [user guide](docs/guide/first-roll.md) walks you through your first roll.

## Install

Halid is free, for macOS, Windows and Linux. Download it from the
[latest release](https://github.com/halid-app/halid/releases/latest).

**macOS 13 or later** (Apple silicon and Intel). Paste this into Terminal. It downloads Halid, checks it's the real
thing, and puts it in Applications:

```sh
curl -fsSL https://raw.githubusercontent.com/halid-app/halid/main/install.sh | bash
```

Or download `Halid_<version>_universal.dmg` and drag Halid to Applications.

**Windows 10 and 11.** Download and run `Halid_<version>_x64-setup.exe`.

**Linux** (x86-64). Download the `.AppImage` and make it executable, or install the `.deb`. Either needs WebKitGTK
4.1.

**NixOS and Nix** (x86-64 Linux). Halid's repository is a flake that builds Halid from source:

```sh
nix profile install github:halid-app/halid      # or try it once: nix run github:halid-app/halid
```

On NixOS, add `inputs.halid.url = "github:halid-app/halid";` to your system's flake, and
`halid.packages.${pkgs.system}.default` to `environment.systemPackages`. Nix keeps this Halid up to date
(`nix profile upgrade halid`), so it doesn't offer updates of its own.

<details>
<summary><b>Your computer warns you the first time?</b></summary>

<br>

Halid doesn't go through Apple's and Microsoft's paid signing programmes yet. On a Mac it's signed with its own
certificate, and the Windows installer isn't signed during the beta. So the first launch needs one extra click:

- **macOS**, from the dmg: macOS says it can't check Halid. Open *System Settings → Privacy & Security* and choose
  **Open Anyway**. The install script above skips this question, because it checks the download itself.
- **Windows:** SmartScreen warns about the installer. Choose **More info**, then **Run anyway**.

After that, Halid opens like any other app. [How Halid is signed](docs/code-signing.md).

</details>

Halid can tell you when there's a new version: it asks the first time you open it, and you can change your mind in
*Preferences*.

> [!NOTE]
> Halid is in **public beta**. It works, and it's still changing quickly. [What's new](CHANGELOG.md) lists each
> release, and if something doesn't work, please [tell us](#help-and-feedback).

## Help and feedback

- **In the app,** `⌘?` on a Mac (`F1` on Windows and Linux) opens Help: the keys, the flat-field guide and the welcome.
- **Found a bug?** *Help → Report a problem* starts an issue for you, with the details that help us fix it. Or
  [open an issue](https://github.com/halid-app/halid/issues/new/choose) yourself.
- **Your camera's files don't open?** [Tell us which camera](https://github.com/halid-app/halid/issues/new?template=raw_coverage.yml),
  and we'll look at adding it.
- **A security problem?** Please report it privately, as [SECURITY.md](SECURITY.md) says.

## For developers

Halid is built with Rust and Tauri. [CONTRIBUTING.md](CONTRIBUTING.md) says how changes are made,
[docs/building.md](docs/building.md) how to build and test, and [SPEC.md](SPEC.md) is the full product and technical
spec. Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).

## License

Halid is free and open source, under your choice of the [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE) licence.
Unless you say otherwise, anything you contribute is licensed the same way. The RAW decoder,
[rawler](https://github.com/dnglab/dnglab), is LGPL-2.1, and the app lists every third-party licence
(*Help → Third-party licences*).

The licences cover the code, not the name: **Halid** and its icon are the project's, as [TRADEMARKS.md](TRADEMARKS.md)
explains.
