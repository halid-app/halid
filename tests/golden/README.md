# Golden images

`halid-cli` is the golden-image regression harness (SPEC §12). Every comparison
uses CIEDE2000 with the spec limits: **mean ≤ 1.0 and max ≤ 3.0**.

## Synthetic cases (always available)

```sh
cargo run --release -p halid-cli -- golden check --synthetic
```

These generate negatives with a known orange mask, known densities, known
vignetting and a matching flat-field frame, write them as 14-bit Bayer or
X-Trans DNGs, convert them with the normal `convert` code path, and compare
each output against its expected positive. The expected positive is computed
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
4. Convert and **review the output by eye** (and, for the ColorChecker,
   check the neutrals), then write the references:
   `halid golden bless --manifest tests/golden/manifest.toml --case <name>`.
   References land in `tests/golden/reference/<name>/<frame>.tif`.
5. From then on, `halid golden check --manifest tests/golden/manifest.toml`
   converts the roll again and compares pixel by pixel.

If the fixtures are un-pulled LFS pointer files, `golden check` reports that
instead of passing. Missing references are reported as failures, never
skipped silently.

Not implemented yet: the ColorChecker neutrality check after auto-neutral
(auto-neutral is FR-LVL-07, P1).
