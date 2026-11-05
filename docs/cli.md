# The `halid` command line tool

`halid convert` converts a roll without the app, as the app would: for a batch, a script, or a quick look. A scan
of a roll is a folder of RAW files, one frame per file (CR2, CR3, NEF, ARW, RAF, ORF, RW2, PEF, DNG; see
[supported cameras](cameras.md)). On macOS, `brew install halid-app/tap/halid` installs it; elsewhere,
[build it](building.md).

```sh
halid convert <scan-dir> --film c41 --flat flat.NEF --steps f012:d=2,m=-1 --out <dir>
```

It runs the app's own engine headless, so a folder converts as the app
converts it: it's imported (or found in the library), analysed, edited by
the flags and exported by the app's export runner. It writes nothing into
the folder unless `--save` says so. `halid convert --help` lists every
flag, with its default.

- `--film c41|bw`: film type.
- `--flat FILE`: flat-field frame, the scan's setup's from now on.
  Recommended but optional; without it the tool prints a notice and masks
  edge falloff in the level statistics.
- `--steps FRAME:k=v,...`: Lab steps. Keys are `d`, `c`, `m`, `y`, `k` and `s`,
  and the values are absolute step counts. Frames are named `f012`, `12`,
  a file name, or `*` for all. Repeat the flag or separate frames with `;`.
  Signs follow print density: `+d` darker, `+c` more cyan.
- `--levels roll|frame`: roll-wide (default) or per-frame auto levels;
  `--clip-low`, `--clip-high`: the share of pixels clipped at each end.
- `--space srgb|adobergb|prophoto`, `--format tiff|jpeg`, `--quality 1-100`
  (JPEG), `--compression deflate|none` (TIFF), `--size full|proxy` (a quick
  draft from the superpixel decode).
- `--template TEMPLATE`: file names (FR-EXP-04), `{original}` by default.
  Tokens: `{original}`, `{roll}`, `{stock}`, `{scan}`, `{variant}`, `{frame}`,
  `{n}`, `{shotDate}`, `{scanDate}`; numbers take a width (`{frame:02}`), and
  `/` makes a folder. Names are lowercase with underscores (`DSC_0751.NEF`
  exports as `dsc_0751.tif`), and names that clash get `_2`, `_3`.
- `--if-exists keep-both|skip|replace`: a file that's already there is kept
  (the new one gets `_2`, the default), left, or replaced. Never silently.
- `--no-metadata`: the files leave out what they otherwise carry, as the
  app's *Metadata* setting does: the scanning camera's EXIF and the roll's
  details as XMP ([Export](guide/export.md#metadata)).
- `--base-region FRAME:x,y,w,h`: the film base sampled from a region of a
  frame's rebate (full-resolution pixels), for every frame. A region on the
  picture is refused, as in the app (FR-CONV-03).
- `--invert-density`, `--invert-color`: read `--steps` and the readouts the
  other way round (FR-LAB-05). Steps are saved in print density either way.
- `--step-density`, `--step-color`: step sizes.
- Each frame is found on its capture (FR-GEO-01): its corners, inside the
  holder and the rebate, and its film base from the rebate. A frame
  detection was unsure of is logged, to check. `--crop x0,y0,x1,y1` places
  the corners by hand instead (full-resolution pixels, every frame whose
  corners weren't placed yet), and `--rotate FRAME:turns` turns a frame
  (quarter turns clockwise). The crop inside the corners keeps the format's
  aspect (3:2 on 35mm).
- `--straighten FRAME:degrees` (clockwise, ±10), `--perspective auto|off`
  (rectify the frame from its corners, or only turn it), `--k1 v` (the
  lens's distortion) and `--mirrored` (the captures are mirror images of the
  film): the last two go in the scan's setup.
- `--bw-source luminance|r|g|b`: the channel a B&W frame is made from.
  Default: the variant's.
- `--print-gamma`, `--print-n0`, `--print-range`: print-curve overrides for
  tuning, and `--no-outlier-rejection`: every frame pooled into the roll's
  levels. Never saved.
- `--save`: write the scan's state to `<scan>/.halid/` (`scan.json` and the
  variants that changed). Later runs, and the app, read it back. An M0
  `roll.json` is migrated as it's read (and kept as `roll.json.v1`).
- `--variant ID`: the variant to render and save. Default: the roll's pick
  if the scan is in the library, else `default`.
- `--data-dir DIR`: where the library and the state of read-only scan
  folders live (default: the app's data directory, or `$HALID_DIR/data`
  when `HALID_DIR` is set, as for the app).

`halid probe <files>` shows what the decoder sees in RAW files.
`halid golden library --out DIR --rolls 500` writes a library of that many
rolls to try the app at scale: start it with `HALID_DIR=DIR/app`.
`halid golden detect` and `halid golden bless-detect` check frame detection
against crops a person checked: see
[tests/golden/README.md](../tests/golden/README.md#frame-detection).

To try it without negatives:

```sh
halid golden synth --out /tmp/synth       # 12-frame C-41 roll, X-Trans and B&W rolls, flats
halid convert /tmp/synth/c41-bayer/roll --film c41 --flat /tmp/synth/c41-bayer/flat.dng \
  --steps f012:d=2,m=-1 --out /tmp/synth/out
halid golden synth --capture --out /tmp/captures   # whole captures in their holders, with truth.json
halid convert /tmp/captures/35mm/roll --out /tmp/captures/out
```

The synthetic charts fill their captures, with nothing around them, so
their frames come out whole and marked to check.
