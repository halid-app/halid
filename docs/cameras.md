# Supported cameras

Halid reads the RAW files of the camera you scan with, through [rawler](https://github.com/dnglab/dnglab), which
knows about 740 camera models. It reads every format below, with the known gaps listed. If your camera's files don't
open, or look wrong, [tell us](https://github.com/halid-app/halid/issues/new?template=raw_coverage.yml): every report
helps.

| Format | Makes | Tested | Known gaps |
|---|---|---|---|
| CR2 | Canon | 5D Mark III, RAW and sRAW | — |
| CR3 | Canon | R5 II, R6 II, R6 III; RAW and C-RAW | A dual-pixel RAW's second image isn't read |
| NEF | Nikon | D780 (lossy), Z f (lossless) | **High Efficiency (HE and HE★) isn't read** |
| ARW | Sony | A7R V, A7 IV, A7 V (lossless) | **The A7 V's compressed modes aren't read** |
| RAF | Fujifilm | X-T5, X-T4 (X-Trans), GFX 50S II, X-A10 (Bayer) | — |
| ORF | OM System, Olympus | OM-1 (and its 50 MP High Res), E-M1 III | — |
| RW2 | Panasonic | LX7, GH5 II, GH6, S5 II | — |
| PEF | Pentax | K-3 III, K-1 II | Pixel Shift: the first image only |
| DNG | any | Adobe DNG Converter, iPhone ProRAW, Pentax in-camera | — |

- **A camera rawler doesn't know** can't be read in its own format: a body newer than the rawler release Halid
  ships with, for example. DNG has no such limit.
- **The way round any gap:** convert the files to DNG with Adobe DNG Converter (free), and import the DNGs.
- X-Trans files are demosaiced with Markesteijn at full resolution; Bayer files with PPG.
- Halid doesn't apply the camera's orientation flag: you turn a frame with `[` and `]` if you need to.

"Tested" means sample files from [raw.pixls.us](https://raw.pixls.us) decoded correctly at preview and full size;
[docs/raw-coverage.md](raw-coverage.md) has the details. Other models in the same format usually work too.

## Reporting a camera

[Open a RAW report](https://github.com/halid-app/halid/issues/new?template=raw_coverage.yml) with:

- the camera, and the RAW mode or compression (for example *HE★*, *C-RAW*, *lossless compressed*);
- what happened: the error Halid showed, or what looks wrong;
- *Help → Copy diagnostics*, pasted in;
- if you can, a sample file: [raw.pixls.us](https://raw.pixls.us) takes public-domain samples, which help everyone.
