# Halid

**A film negative converter for camera scans: a whole roll, corrected in minutes, hands on the keyboard.**

You photograph your negatives with a digital camera, a macro lens and a light. Halid turns those RAW files into
positives: it takes out the film's orange mask, inverts each colour layer, evens out the light, and finds each
frame on its capture. Then you go through the roll the way an operator works a lab scanner: every frame starts
auto-corrected, you nudge the ones that are off in density and colour steps, accept them, and export.

- **Whole rolls, not single files.** Frames are shown as the film strips you cut, and share the roll's levels, so a
  roll looks like one roll.
- **Lab-scanner corrections.** Density, cyan, magenta, yellow, contrast and saturation, in fixed steps from the auto
  result. Step 0 is always "as auto-corrected", so the readout shows exactly what you changed.
- **Keyboard first.** Every action has a key, `?` lists the ones that work where you are, and any of them can be
  rebound.
- **Your files stay where they are.** Halid never moves, renames or changes a RAW file. Its settings for a scan are
  kept in a hidden `.halid` folder beside the RAWs.
- **Offline.** No account, no telemetry, and no network access of its own ([privacy](docs/privacy.md)).
- **macOS, Windows and Linux.**

Halid is in **public beta**: it works, and it's still changing. [CHANGELOG.md](CHANGELOG.md) says what's new.

## Install

Download the latest release from [Releases](https://github.com/halid-app/halid/releases):

| System | File | The first time you open it |
|---|---|---|
| macOS 13 or later, Apple silicon and Intel | The install script below, or `Halid_<version>_universal.dmg` | The script needs nothing more. From the dmg, drag Halid to Applications. Halid isn't notarized, so the first time macOS says it can't check it: open *System Settings → Privacy & Security* and choose **Open Anyway**. |
| Windows 10 and 11 | `Halid_<version>_x64-setup.exe` | Until the installer is code-signed, SmartScreen warns about it: choose **More info**, then **Run anyway**. |
| Linux, x86-64 | `Halid_<version>_amd64.AppImage` or `Halid_<version>_amd64.deb` | Make the AppImage executable (`chmod +x`) and run it, or install the `.deb`. Either needs WebKitGTK 4.1. |

Halid can tell you when a new release is out: the welcome asks the first time you open it, and *Preferences → Check
for updates* changes it later. It's off unless you say yes; on, it looks once a day when Halid opens. *Help → Check for
updates…* looks once, when you ask.

On a Mac, the install script downloads the latest release, checks that it's Halid's (its checksum, and that it's
signed with Halid's own certificate), and puts it in Applications, without macOS's question:

```sh
curl -fsSL https://raw.githubusercontent.com/halid-app/halid/main/install.sh | bash
```

Homebrew installs the `halid` command line tool: `brew install halid-app/tap/halid`.

## Your first roll

1. **Import** (`Ctrl+I`, or drop the folder on the window). A scan is one folder of RAW files, one frame per file.
2. **Say what the roll is:** the film stock and the format, and if you like the dates, camera and lens.
3. **Add a flat-field.** One shot of just your light, through your lens, evens out the corners. It's optional, but
   strongly recommended: the [flat-field guide](docs/guide/flat-field.md) says how to shoot one.
4. **Review** the roll with the arrow keys. `Enter` accepts a frame that looks right; `X` skips a blank.
5. **Edit** (`Z`) a frame that's off: `W` and `S` for density; `U` `J`, `I` `K` and `O` `L` for cyan, magenta and
   yellow. `Enter` accepts it and goes on to the next.
6. **Export** (`Ctrl+E`): 16-bit TIFF or JPEG, into an `export` folder beside the RAWs, or a folder you choose.

The [user guide](docs/guide/README.md) covers each step, and [supported cameras](docs/cameras.md) lists the RAW
files Halid reads.

## Help and feedback

- In the app, `F1` opens Help: the shortcuts, the flat-field guide, the welcome and the licences.
- **Found a bug?** *Help → Report a problem* opens a new issue in your browser with the app's diagnostics in it, only
  when you ask. You can also [open an issue](https://github.com/halid-app/halid/issues/new/choose) yourself.
- **Your camera's files don't open?** [Tell us which camera](https://github.com/halid-app/halid/issues/new?template=raw_coverage.yml).
- **A security problem?** Please don't open an issue: [SECURITY.md](SECURITY.md) says how to report it privately.

## Contributing

Halid is open source. [CONTRIBUTING.md](CONTRIBUTING.md) says how changes are made, and
[docs/building.md](docs/building.md) how to build and test it. [SPEC.md](SPEC.md) is the product and technical
spec. The `halid` command line tool converts a roll without the app: see [docs/cli.md](docs/cli.md).

Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

The RAW decoder, `rawler`, is LGPL-2.1. The app carries every third-party notice (*Help → Third-party licences*).

The licences cover the code, not the name: **Halid** and its icon are the project's, as
[TRADEMARKS.md](TRADEMARKS.md) explains.
