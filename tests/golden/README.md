# Golden images

`halid-cli` is the golden-image regression harness (SPEC §12). Every comparison
uses CIEDE2000 with the spec limits: **mean ≤ 1.0 and max ≤ 3.0**.

## Synthetic cases (always available)

```sh
just golden
```

These generate negatives with a known orange mask, known densities, known
vignetting and a matching flat-field frame, write them as 14-bit Bayer or
X-Trans DNGs, convert them through the app's engine as the app exports them,
and compare each output against its expected positive. The expected positive is computed
in `f64` from the §8 formulas (`crates/halid-cli/src/synthroll.rs`); no
reference images are stored. Cases: C-41 Bayer (12 frames, including
`f012:d=2,m=-1`), C-41 X-Trans (4) and B&W (4), with D, C, M, Y and K steps.

## Real negatives (pending fixtures)

The plan in §12 calls for C-41 and B&W negatives from several cameras
(including X-Trans) and a ColorChecker shot on film. None are in the
repository yet, so `manifest.toml` has no cases. To add one:

1. Install Git LFS (`git lfs install`). The paths below are already tracked
   by `/.gitattributes`.
2. Put the roll under `tests/golden/fixtures/<name>/` (RAW frames) and the
   flat next to it.
3. Add a `[[case]]` to `manifest.toml` (see the commented example).
4. Convert it, `just golden --manifest tests/golden/manifest.toml --case <name>
   --work <dir>`, and **review the output by eye** in `<dir>/manifest/<name>/out`
   (and, for the ColorChecker, check the neutrals), then write the references:
   `just cli golden bless --manifest tests/golden/manifest.toml --case <name>`.
   References land in `tests/golden/reference/<name>/<frame>.tif`.
5. From then on, `just golden --manifest tests/golden/manifest.toml`
   converts the roll again and compares pixel by pixel; `--case <name>`
   checks that case alone, as it does a synthetic roll's
   (`just golden --case c41-xtrans`).

If the fixtures are un-pulled LFS pointer files, `golden check` reports that
instead of passing. Missing references are reported as failures, never
skipped silently.

Not implemented yet: the ColorChecker neutrality check after auto neutral
(FR-LVL-07). It waits for a ColorChecker shot on film among the fixtures.

## Frame detection

`halid golden detect` checks frame detection (FR-GEO-01) as the golden
images check the colour: against what a person has seen to be right. It
runs the analysis's own detection path on each roll (each frame decoded,
flat-fielded and observed on its detail proxy, then placed in the roll's
setup)
and reports, per roll:

- the frames detection is **sure** of, right and wrong. A frame sure and
  wrong is the failure, for the operator isn't asked to check it, and the
  command exits non-zero on one;
- the frames it is **unsure** of, right and wrong: each shows CHECK CROP
  and costs the operator a look;
- how far the corners are off, as a share of the frame's short side. A
  frame is right within 0.5% (`--tolerance`);
- the spread of the frames' film base samples, in log density.

```sh
just golden-detect                      # the synthetic captures, whose truth is known
just golden-detect --manifest ~/scans/detect.toml --sheet /tmp/sheets --json before.json
```

`--sheet` draws two sheets for each roll, numbered as the report numbers
the frames, with the truth in blue and what was found in green when sure,
red when not: `<roll>.jpg` shows each capture whole, and
`<roll>-corners.jpg` each frame's four corners close up, at three times the
detail proxy's size, where a crop can be checked to the pixel. `--json`
writes every frame's result, to compare two builds.

### A roll and its truth

Real rolls and their truth stay out of the repository: keep a manifest of
your own, its paths relative to it or absolute. The rolls are only read.

```toml
[[detect]]
name = "portra400-holder"
roll = "/Users/me/Scans/Portra 400"     # a scan folder
truth = "truth/portra400-holder.json"   # written by bless-detect
# flat = "…/flat.RW2"     default: the flat-field of the scan's saved setup
# format = "35mm"         default: the scan's saved format; needed for a folder never imported
```

To give a roll its truth:

1. Run `just golden-detect --manifest <file> --case <name> --sheet <dir>`,
   and look at the roll's sheets: the overview for crops that are plainly
   wrong, the close-ups for the edge each corner sits on.
2. Bless the frames whose crop is right, as found:
   `halid golden bless-detect --manifest <file> --case <name> --frames all --except _1122244.RW2,_1122251.RW2`,
   or name them with `--frames`.
3. Put the others right in the app, **on a copy of the roll**, since import
   writes the scan's state next to its RAW files: place their corners
   (Frame tab, *Edit corners…*). Then bless those:
   `halid golden bless-detect --manifest <file> --case <name> --placed <the copy>`.

The truth then stays as it was blessed, whatever a later detection finds. A
frame with no truth yet counts as unchecked.

A change to detection quotes the report before and after: the synthetic
captures, and the real rolls when there's a manifest.
