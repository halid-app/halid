# RAW format coverage of rawler 0.8.0 (SPEC §14.1, "RAW coverage")

**Question.** Does `rawler` cover every FR-IMP-02 format, CR3 and X-Trans RAF
included, at the quality needed?

**Short answer.** Yes for every format, with three gaps that decide the
LibRaw question:

1. **Nikon High Efficiency NEF (HE and HE★, TicoRAW)** is rejected by design
   (`src/decoders/nef.rs:205-207`). HE is offered on the Z 8, Z 9, Z f,
   Z6III, Z5II, Z50II and ZR.
2. **Sony ARW compression 32766** ("arw6", the A7 V's *compressed* and *HQ
   compressed* modes) is not implemented (`decompressors/arw6/mod.rs:7-9`).
   The A7 V's lossless files decode.
3. **Proprietary formats need the exact camera and mode in rawler's built-in
   camera database** (738 models). A missing camera fails with
   "Unknown camera" (`src/decoders/mod.rs:1064-1074`), e.g. the Sony
   ILME-FX2, the Canon EOS R1, or any body newer than the rawler release.
   DNG has no such requirement.

Recommendation: keep rawler as the primary decoder. Plan a fallback (LibRaw
via FFI, or asking users to convert to DNG) only for HE/HE★, arw6 and
unlisted cameras. Whether LibRaw itself decodes HE/HE★ and arw6 was **not**
tested.

## Evidence

Checked on 2026-09-30 by source audit of `rawler-0.8.0` from crates.io and
by decoding 36 CC0 sample files from [raw.pixls.us](https://raw.pixls.us)
(sha256 verified against the site listing), first with a plain rawler probe
and then through `halid-raw` itself:

```sh
FC_RAW_SAMPLES=<folder> cargo test --release -p halid-raw --test decode real_samples -- --nocapture
```

`halid-raw` decoded **31 of 36** at proxy (superpixel) and full resolution
(PPG / Markesteijn), with consistent proxy and full sizes and a D65 colour
matrix for every file. The 5 failures returned errors; none panicked.

| Format | Samples decoded | Tested variants | Gaps |
|---|---|---|---|
| CR2 | 2 / 2 | 5D Mark III RAW, sRAW1 (→ linear RGB) | — |
| CR3 | 5 / 5 | R5 II RAW and C-RAW, R6 II and R6 III C-RAW, R5 dual-pixel (main image) | Dual-pixel second frame not exposed |
| NEF | 2 / 5 | D780 lossy type 2, Z f 14-bit lossless | **HE/HE★ rejected** (Z 8, Z f, Z6III samples) |
| ARW | 5 / 7 | A7R V compressed, A7 IV uncompressed/lossless/compressed, A7 V lossless | **Compression 32766** (A7 V HQ); **ILME-FX2 not in database** |
| RAF | 4 / 4 | X-T5 lossy and X-T4 lossless (**X-Trans**), GFX 50S II lossy and X-A10 uncompressed (Bayer) | — |
| ORF | 3 / 3 | OM-1, OM-1 High Res 50 MP, E-M1 III | — |
| RW2 | 4 / 4 | v4 (LX7), v6 (GH5 II), v8 (GH6, S5 II) | v5, v7 implemented but untested |
| PEF | 2 / 2 | K-3 III, K-1 II | Pixel Shift: first frame only (source) |
| DNG | 4 / 4 | Adobe DNG Converter LJPEG and lossy, iPhone ProRAW, Pentax in-camera | JPEG XL outside 8/16-bit, integer Deflate, `ColorMatrix3` (source only) |

## Notes for the pipeline

* **X-Trans.** rawler reads the real 6×6 layout from the file. `halid-raw`
  builds proxies with a 3×3 superpixel (every block has 2 R, 5 G, 2 B) and
  full-resolution images with rawler's Markesteijn demosaic. rawler's own
  default develop path uses only bilinear for X-Trans.
* **Bayer** full resolution uses rawler's PPG, the only full-quality Bayer
  demosaic rawler has (no AHD/RCD/AMaZE).
* **rawler bugs** (worth reporting upstream):
  * Markesteijn relies on wrapping `usize` arithmetic in `CFA::color_at`
    (`cfa.rs:168`) and panics in builds with overflow checks. The workspace
    disables overflow checks for the `rawler` package in dev and test
    builds.
  * For a DNG with an ActiveArea, `get_cfa` in `decoders/dng.rs` converts
    the active-area-relative `CFAPattern` with the wrong shift direction.
    Bayer is unaffected (±1 is the same mod 2). X-Trans DNGs whose
    ActiveArea offset isn't a multiple of 6 would decode with red and blue
    swapped. `halid-raw` re-shifts the pattern (`sensor_cfa`). rawler also
    leaves the DNG black-level pattern anchored at the sensor origin
    instead of the ActiveArea; `halid-raw` anchors it correctly. Both are
    covered by synthetic DNG tests.
* **Orientation** from the RAW is not applied by rawler, and not by `halid-raw`
  either: the geometry (`rotate90`, `flip`) is the operator's.
* **Panics.** rawler catches decoder panics and returns an error, and
  `halid-raw` wraps decoding in `catch_unwind` too. Both need `panic = "unwind"`
  (the default).
* **License.** rawler is **LGPL-2.1**. `halid-raw` itself stays
  MIT OR Apache-2.0, but a distributed binary statically links rawler, so
  the LGPL relinking terms apply to it. For an open-source app, publishing
  the source satisfies that. SPEC v0.4 now lists rawler in the §14.1
  licence row.
