//! Stages 9 and 10: working-space colour and the output transform.
//!
//! ```text
//!  9  RGB = sat(M_cam→2020 · P)                (linear Rec.2020)
//! 10  out = OETF(M_2020→export · RGB)
//! ```
//!
//! Every step of stage 9 is linear, so stages 9–10 fold into one 3×3 matrix
//! followed by clipping and the export OETF. B&W skips stage 9.
//!
//! Renders for files ([`render_u16`], [`render_rows_u16`], [`render_u8`])
//! write the frame's own channels: one for B&W, which is exported as
//! greyscale (FR-EXP-01), three for colour. Renders for the screen
//! ([`render_encoded`]) are always RGB, a B&W frame as equal R, G and B.

use rayon::prelude::*;

use crate::color::{self, mat_mul, Mat3, OutputSpace};
use crate::density::DensityImage;
use crate::image::RgbImage;
use crate::lut::Lut;
use crate::model::FilmType;

/// Stage 9 parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorParams {
    /// `M_cam→2020`, white-preserving (see [`color::camera_to_rec2020`]).
    pub cam_to_2020: Mat3,
    /// Saturation factor; 1 leaves colours unchanged, 0 is greyscale.
    pub saturation: f32,
}

impl Default for ColorParams {
    fn default() -> Self {
        Self {
            cam_to_2020: color::IDENTITY,
            saturation: 1.0,
        }
    }
}

/// Stages 9–10 resolved to a matrix and an OETF.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutputTransform {
    pub matrix: [[f32; 3]; 3],
    pub space: OutputSpace,
    /// B&W: one channel, and no stage 9.
    pub mono: bool,
}

impl OutputTransform {
    pub fn color(params: &ColorParams, space: OutputSpace) -> Self {
        let luma = color::rec2020_luma().map(|v| v as f64);
        let f = params.saturation as f64;
        let mut sat = [[0.0; 3]; 3];
        for (i, row) in sat.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = (1.0 - f) * luma[j] + if i == j { f } else { 0.0 };
            }
        }
        let working = mat_mul(&sat, &params.cam_to_2020);
        let m = mat_mul(&space.from_rec2020(), &working);
        Self {
            matrix: color::mat_to_f32(&m),
            space,
            mono: false,
        }
    }

    pub fn mono(space: OutputSpace) -> Self {
        Self {
            matrix: color::mat_to_f32(&color::IDENTITY),
            space,
            mono: true,
        }
    }

    /// Stages 9–10 for a film: B&W skips stage 9, and `saturation` with it.
    pub fn for_film(
        film: FilmType,
        cam_to_2020: &Mat3,
        saturation: f32,
        space: OutputSpace,
    ) -> Self {
        match film {
            FilmType::C41 => Self::color(
                &ColorParams {
                    cam_to_2020: *cam_to_2020,
                    saturation,
                },
                space,
            ),
            FilmType::Bw => Self::mono(space),
        }
    }

    /// Linear positive → encoded export RGB in [0, 1].
    #[inline]
    pub fn apply_rgb(&self, p: [f32; 3]) -> [f32; 3] {
        let v = color::apply_mat_f32(&self.matrix, p);
        v.map(|c| self.space.encode(c))
    }

    #[inline]
    pub fn apply_mono(&self, p: f32) -> f32 {
        self.space.encode(p)
    }
}

/// A capture as the negative it is, for §9.4's capture view (the base
/// eyedropper and the frame's corners, FR-CONV-03, FR-LENS-04): stage 2's
/// linear camera RGB, balanced on its brightest light (the light through
/// sprocket holes, or the film base where none shows), through the camera
/// matrix to sRGB. Nothing is inverted: the rebate shows as the film's base
/// colour, the holder as black. A flat-field's picture is drawn the same
/// way, from its stage 1: the bare light, white where it's brightest
/// (FR-IMP-06).
pub fn negative_preview(
    img: &RgbImage,
    clipped: &crate::image::Mask,
    cam_to_2020: &Mat3,
) -> RgbImage {
    negative_preview_on(img, negative_white(img, clipped), cam_to_2020)
}

/// The brightest light of a capture's stage 2, which [`negative_preview`]
/// balances on: each channel's 99.9th percentile of unclipped pixels, on a
/// subsample.
pub fn negative_white(img: &RgbImage, clipped: &crate::image::Mask) -> [f32; 3] {
    let step = (img.data.len() / 200_000).max(1);
    let mut white = [1f32; 3];
    for (c, w) in white.iter_mut().enumerate() {
        let mut v: Vec<f32> = img
            .data
            .iter()
            .zip(&clipped.data)
            .step_by(step)
            .filter(|(_, &clip)| !clip)
            .map(|(p, _)| p[c])
            .collect();
        if v.is_empty() {
            continue;
        }
        let k = ((v.len() - 1) as f64 * 0.999) as usize;
        *w = *v.select_nth_unstable_by(k, f32::total_cmp).1;
        if w.is_nan() || *w <= 0.0 {
            *w = 1.0;
        }
    }
    white
}

/// Part of a capture as the negative it is, balanced on `white`, the whole
/// capture's ([`negative_white`]): it looks as it does in the whole.
pub fn negative_preview_on(img: &RgbImage, white: [f32; 3], cam_to_2020: &Mat3) -> RgbImage {
    let xf = OutputTransform::color(
        &ColorParams {
            cam_to_2020: *cam_to_2020,
            saturation: 1.0,
        },
        OutputSpace::Srgb,
    );
    let data = img
        .data
        .par_iter()
        .map(|p| xf.apply_rgb([p[0] / white[0], p[1] / white[1], p[2] / white[2]]))
        .collect();
    RgbImage::from_vec(img.width, img.height, data)
}

/// Run stages 6–10 on one pixel of a density frame.
#[inline]
fn pixel(density: &DensityImage, lut: &Lut, xf: &OutputTransform, i: usize) -> [f32; 3] {
    match density {
        DensityImage::Rgb(img) => {
            let d = img.data[i];
            let p = [
                lut.channels[0].eval(d[0]),
                lut.channels[1].eval(d[1]),
                lut.channels[2].eval(d[2]),
            ];
            xf.apply_rgb(p)
        }
        DensityImage::Gray(img) => {
            let v = xf.apply_mono(lut.channels[0].eval(img.data[i]));
            [v; 3]
        }
    }
}

/// Stages 6–10, output as encoded `f32` RGB in [0, 1].
pub fn render_encoded(density: &DensityImage, lut: &Lut, xf: &OutputTransform) -> RgbImage {
    let (w, h) = density.dims();
    let data = (0..w * h)
        .into_par_iter()
        .map(|i| pixel(density, lut, xf, i))
        .collect();
    RgbImage::from_vec(w, h, data)
}

/// Stages 6–10 straight to interleaved 16-bit samples, the frame's own
/// channels ([`DensityImage::layout`]), with no f32 intermediate image,
/// which keeps full-resolution export memory down.
pub fn render_u16(density: &DensityImage, lut: &Lut, xf: &OutputTransform) -> Vec<u16> {
    let (w, h) = density.dims();
    let mut out = vec![0u16; w * h * density.channels()];
    out.par_chunks_mut(w * density.channels())
        .enumerate()
        .for_each(|(y, row)| render_rows_u16(density, lut, xf, y, row));
    out
}

/// Stages 6–10 for rows `row0..` into `out`: interleaved 16-bit samples of
/// the frame's own channels, a whole number of rows. Lets an encoder render
/// strip by strip without a full-frame output buffer.
pub fn render_rows_u16(
    density: &DensityImage,
    lut: &Lut,
    xf: &OutputTransform,
    row0: usize,
    out: &mut [u16],
) {
    let (w, _) = density.dims();
    let n = density.channels();
    for (dy, row) in out.chunks_exact_mut(w * n).enumerate() {
        let base = (row0 + dy) * w;
        for (x, px) in row.chunks_exact_mut(n).enumerate() {
            let p = pixel(density, lut, xf, base + x);
            px.iter_mut().zip(p).for_each(|(o, v)| *o = quantize_u16(v));
        }
    }
}

/// Stages 6–10 to interleaved 8-bit samples of the frame's own channels,
/// with TPDF dither (NFR-QUAL-01). The dither is a deterministic function
/// of position and `seed`.
pub fn render_u8(density: &DensityImage, lut: &Lut, xf: &OutputTransform, seed: u32) -> Vec<u8> {
    let (w, h) = density.dims();
    let n = density.channels();
    let mut out = vec![0u8; w * h * n];
    out.par_chunks_mut(w * n).enumerate().for_each(|(y, row)| {
        for (x, px) in row.chunks_exact_mut(n).enumerate() {
            let p = pixel(density, lut, xf, y * w + x);
            for (c, o) in px.iter_mut().enumerate() {
                *o = quantize_u8_dither(p[c], x as u32, y as u32, c as u32, seed);
            }
        }
    });
    out
}

/// Encoded `f32` RGB to interleaved 8-bit RGB with the same dither as
/// [`render_u8`]: `quantize_u8(&render_encoded(..), seed)` equals
/// `render_u8(.., seed)`.
pub fn quantize_u8(encoded: &RgbImage, seed: u32) -> Vec<u8> {
    let w = encoded.width;
    let mut out = vec![0u8; encoded.len() * 3];
    out.par_chunks_mut(w * 3).enumerate().for_each(|(y, row)| {
        for x in 0..w {
            let p = encoded.data[y * w + x];
            for c in 0..3 {
                row[x * 3 + c] = quantize_u8_dither(p[c], x as u32, y as u32, c as u32, seed);
            }
        }
    });
    out
}

/// Bins per channel in [`OutputStats::histogram`].
pub const HISTOGRAM_BINS: usize = 64;

/// What a render shows (§9.4): the histogram, the clipping and the mean
/// tone, from its encoded output.
#[derive(Clone, Debug, PartialEq)]
pub struct OutputStats {
    /// One histogram per channel (R, G and B, or one for B&W) of the
    /// encoded values in equal bins; clipped pixels are left out.
    pub histogram: Vec<Vec<f32>>,
    /// Share of pixels clipped at black and at white (a channel at 0 or 1).
    pub clip_low: f32,
    pub clip_high: f32,
    /// Mean luminance relative to middle grey (18%), in EV.
    pub ev: f32,
}

/// Whether an encoded pixel clips at black and at white: a channel at 0 or
/// at 1. What the statistics count and the clipping warnings mark.
#[inline]
pub fn clips(p: [f32; 3]) -> (bool, bool) {
    (p.iter().any(|&v| v <= 0.0), p.iter().any(|&v| v >= 1.0))
}

/// Which end a clipping mask marks (FR-VIEW-04).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClipEnd {
    Shadows,
    Highlights,
}

/// A mask of the pixels that clip at one end, one byte per pixel: 255
/// where they clip, 0 elsewhere.
pub fn clip_mask(encoded: &RgbImage, end: ClipEnd) -> Vec<u8> {
    encoded
        .data
        .iter()
        .map(|&p| {
            let (lo, hi) = clips(p);
            if (end == ClipEnd::Shadows && lo) || (end == ClipEnd::Highlights && hi) {
                255
            } else {
                0
            }
        })
        .collect()
}

/// [`OutputStats`] of an encoded render, from every `step`th pixel in each
/// direction (a subsample, §9.4). `mono`: one channel (B&W renders write
/// equal R, G and B).
pub fn output_stats(
    encoded: &RgbImage,
    space: OutputSpace,
    mono: bool,
    step: usize,
) -> OutputStats {
    let channels = if mono { 1 } else { 3 };
    let mut histogram = vec![vec![0f32; HISTOGRAM_BINS]; channels];
    let (mut low, mut high, mut n, mut luma) = (0usize, 0usize, 0usize, 0f64);
    let weights = [0.2126f64, 0.7152, 0.0722];
    let step = step.max(1);
    for y in (0..encoded.height).step_by(step) {
        for x in (0..encoded.width).step_by(step) {
            let p = encoded.data[y * encoded.width + x];
            n += 1;
            let (lo, hi) = clips(p);
            low += lo as usize;
            high += hi as usize;
            luma += if mono {
                space.decode(p[0]) as f64
            } else {
                (0..3)
                    .map(|c| weights[c] * space.decode(p[c]) as f64)
                    .sum::<f64>()
            };
            if lo || hi {
                continue;
            }
            for (c, bins) in histogram.iter_mut().enumerate() {
                bins[((p[c] * HISTOGRAM_BINS as f32) as usize).min(HISTOGRAM_BINS - 1)] += 1.0;
            }
        }
    }
    let n_f = n.max(1) as f64;
    let mean = (luma / n_f).max(1e-6);
    OutputStats {
        histogram,
        clip_low: (low as f64 / n_f) as f32,
        clip_high: (high as f64 / n_f) as f32,
        ev: (mean / 0.18).log2() as f32,
    }
}

/// The densities a levels view draws (§9.4): 0 to this, above the base.
pub const DENSITY_HISTOGRAM_MAX: f32 = 2.2;

/// A histogram per channel of a frame's stage-5 density (its uncorrected
/// `D`, what levels are taken from), from every `step`th pixel in each
/// direction, leaving out excluded pixels: `HISTOGRAM_BINS` bins from 0 to
/// [`DENSITY_HISTOGRAM_MAX`], the ends taking what lies beyond.
pub fn density_histogram(
    density: &DensityImage,
    excluded: &crate::image::Mask,
    step: usize,
) -> Vec<Vec<f32>> {
    let (w, h) = density.dims();
    let channels = density.channels();
    let mut out = vec![vec![0f32; HISTOGRAM_BINS]; channels];
    let bin = |d: f32| {
        ((d / DENSITY_HISTOGRAM_MAX * HISTOGRAM_BINS as f32).max(0.0) as usize)
            .min(HISTOGRAM_BINS - 1)
    };
    for y in (0..h).step_by(step.max(1)) {
        for x in (0..w).step_by(step.max(1)) {
            let i = y * w + x;
            if excluded.data[i] {
                continue;
            }
            for (hist, &d) in out.iter_mut().zip(density.samples(i)) {
                hist[bin(d)] += 1.0;
            }
        }
    }
    out
}

#[inline]
pub fn quantize_u16(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16
}

#[inline]
fn hash32(mut x: u32) -> u32 {
    // "lowbias32" integer hash (C. Wellons).
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

/// Triangular-PDF dither noise in (−1, 1) LSB.
#[inline]
pub fn tpdf_noise(x: u32, y: u32, c: u32, seed: u32) -> f32 {
    let k = hash32(
        x.wrapping_mul(0x9e37_79b9)
            ^ hash32(y.wrapping_add(seed.wrapping_mul(0x85eb_ca6b)))
            ^ c.wrapping_mul(0xc2b2_ae35),
    );
    let a = (k & 0xffff) as f32 / 65536.0;
    let b = (k >> 16) as f32 / 65536.0;
    a + b - 1.0
}

#[inline]
pub fn quantize_u8_dither(v: f32, x: u32, y: u32, c: u32, seed: u32) -> u8 {
    let n = tpdf_noise(x, y, c, seed);
    (v.clamp(0.0, 1.0) * 255.0 + 0.5 + n)
        .floor()
        .clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_stays_neutral_through_stage_9_and_10() {
        let xf = OutputTransform::color(&ColorParams::default(), OutputSpace::ProPhoto);
        let out = xf.apply_rgb([0.18, 0.18, 0.18]);
        assert!(
            (out[0] - out[1]).abs() < 1e-4 && (out[1] - out[2]).abs() < 1e-4,
            "{out:?}"
        );
        assert!((out[0] - OutputSpace::ProPhoto.encode(0.18)).abs() < 1e-4);
    }

    #[test]
    fn a_negative_shows_the_brightest_light_as_white_and_keeps_the_base_colour() {
        // Light through a hole (a few pixels), the orange base and the black
        // holder.
        let light = [0.5, 0.9, 0.6];
        let base = [0.45, 0.4, 0.15];
        let px: Vec<[f32; 3]> = (0..2000)
            .map(|i| {
                if i < 10 {
                    light
                } else if i < 1000 {
                    base
                } else {
                    [0.0; 3]
                }
            })
            .collect();
        let img = RgbImage::from_vec(2000, 1, px);
        let out = negative_preview(&img, &crate::image::Mask::none(2000, 1), &color::IDENTITY);
        let [l, b, h] = [out.data[0], out.data[500], out.data[1500]];
        assert!(l.iter().all(|v| (v - 1.0).abs() < 1e-3), "{l:?}");
        assert!(b[0] > b[1] && b[1] > b[2], "orange: {b:?}");
        assert!(h.iter().all(|v| *v < 1e-3), "{h:?}");
    }

    #[test]
    fn mono_only_encodes() {
        let m = OutputTransform::mono(OutputSpace::Srgb);
        assert!((OutputSpace::Srgb.decode(m.apply_mono(0.1)) - 0.1).abs() < 1e-5);
    }

    #[test]
    fn zero_saturation_is_grey_and_keeps_luminance() {
        let xf = OutputTransform::color(
            &ColorParams {
                saturation: 0.0,
                ..Default::default()
            },
            OutputSpace::Srgb,
        );
        let p = [0.4, 0.1, 0.05];
        let out = xf.apply_rgb(p);
        assert!((out[0] - out[1]).abs() < 1e-4 && (out[1] - out[2]).abs() < 1e-4);
        let y: f32 = color::rec2020_luma()
            .iter()
            .zip(p)
            .map(|(a, b)| a * b)
            .sum();
        assert!((OutputSpace::Srgb.decode(out[0]) - y).abs() < 1e-4);
    }

    #[test]
    fn row_render_matches_full_render() {
        let d = DensityImage::Rgb(RgbImage::from_vec(
            7,
            5,
            (0..35)
                .map(|i| [i as f32 * 0.03, 0.5, 1.0 - i as f32 * 0.02])
                .collect(),
        ));
        let lv = crate::levels::Levels {
            lo: [0.0; 3],
            hi: [1.0; 3],
        };
        let lab = crate::lab::LabCorrection::default();
        let lut = crate::lut::bake(&crate::lut::LutParams {
            levels: &lv,
            lab: &lab,
            lab_config: &crate::lab::LabConfig::default(),
            print: &crate::print::PrintCurve::default(),
            film: crate::model::FilmType::C41,
        });
        let xf = OutputTransform::color(&ColorParams::default(), OutputSpace::Srgb);
        let full = render_u16(&d, &lut, &xf);
        let mut rows = vec![0u16; 2 * 7 * 3];
        render_rows_u16(&d, &lut, &xf, 2, &mut rows);
        assert_eq!(&rows[..], &full[2 * 21..4 * 21]);
    }

    #[test]
    fn quantising_the_encoded_render_is_render_u8() {
        let d = DensityImage::Rgb(RgbImage::from_vec(
            9,
            4,
            (0..36)
                .map(|i| [i as f32 * 0.02, 0.4, 1.0 - i as f32 * 0.01])
                .collect(),
        ));
        let lv = crate::levels::Levels {
            lo: [0.0; 3],
            hi: [1.0; 3],
        };
        let lut = crate::lut::bake(&crate::lut::LutParams {
            levels: &lv,
            lab: &crate::lab::LabCorrection::default(),
            lab_config: &crate::lab::LabConfig::default(),
            print: &crate::print::PrintCurve::default(),
            film: crate::model::FilmType::C41,
        });
        let xf = OutputTransform::color(&ColorParams::default(), OutputSpace::Srgb);
        assert_eq!(
            quantize_u8(&render_encoded(&d, &lut, &xf), 3),
            render_u8(&d, &lut, &xf, 3)
        );
    }

    #[test]
    fn output_stats_count_clipping_and_place_middle_grey_at_zero_ev() {
        let grey = OutputSpace::Srgb.encode(0.18);
        // 2×2: one black, one white, two middle grey.
        let img = RgbImage::from_vec(2, 2, vec![[0.0; 3], [1.0; 3], [grey; 3], [grey; 3]]);
        let s = output_stats(&img, OutputSpace::Srgb, false, 1);
        assert_eq!((s.clip_low, s.clip_high), (0.25, 0.25));
        assert_eq!(s.histogram.len(), 3);
        assert_eq!(
            s.histogram[0].iter().sum::<f32>(),
            2.0,
            "clipped pixels are left out"
        );
        let all_grey = output_stats(
            &RgbImage::from_vec(1, 1, vec![[grey; 3]]),
            OutputSpace::Srgb,
            true,
            1,
        );
        assert!(all_grey.ev.abs() < 1e-3, "{}", all_grey.ev);
        assert_eq!(all_grey.histogram.len(), 1);
    }

    #[test]
    fn quantisation() {
        assert_eq!(quantize_u16(0.0), 0);
        assert_eq!(quantize_u16(1.0), 65535);
        assert_eq!(quantize_u16(2.0), 65535);
        assert_eq!(quantize_u16(-1.0), 0);
        assert_eq!(quantize_u16(0.5), 32768);
    }

    /// A B&W frame is written with one channel (FR-EXP-01). A slow ramp
    /// keeps its levels in 16 bits, and in 8 bits is dithered rather than
    /// cut into bands (NFR-QUAL-01).
    #[test]
    fn a_bw_render_has_one_channel_and_a_ramp_survives_both_depths() {
        let (w, h) = (1024usize, 64usize);
        // Linear positive 0.20 → 0.22: about 3 levels apart in 8-bit sRGB.
        let density = DensityImage::Gray(crate::image::GrayImage::from_vec(
            w,
            h,
            (0..w * h)
                .map(|i| 0.20 + 0.02 * (i % w) as f32 / (w - 1) as f32)
                .collect(),
        ));
        // The identity, so the density is the linear positive.
        let lut = Lut {
            channels: vec![crate::lut::ChannelLut {
                d0: 0.0,
                inv_step: 1.0,
                table: vec![0.0, 1.0],
            }],
        };
        let xf = OutputTransform::mono(OutputSpace::Srgb);
        assert_eq!(density.layout(), crate::image::Channels::Grey);
        let u16s = render_u16(&density, &lut, &xf);
        assert_eq!(u16s.len(), w * h, "one sample per pixel");
        let row: std::collections::BTreeSet<u16> = u16s[..w].iter().copied().collect();
        assert!(
            row.len() > 900,
            "16-bit keeps the ramp's levels: {}",
            row.len()
        );
        let mut rows = vec![0u16; w * 2];
        render_rows_u16(&density, &lut, &xf, 3, &mut rows);
        assert_eq!(rows, u16s[3 * w..5 * w], "strips render the same samples");
        let u8s = render_u8(&density, &lut, &xf, 1);
        assert_eq!(u8s.len(), w * h);
        // Each column's mean over the rows follows the ramp to well under
        // half a level, where plain rounding would step by up to half.
        let worst = (0..w)
            .map(|x| {
                let mean = (0..h).map(|y| u8s[y * w + x] as f32).sum::<f32>() / h as f32;
                let want =
                    OutputSpace::Srgb.encode(0.20 + 0.02 * x as f32 / (w - 1) as f32) * 255.0;
                (mean - want).abs()
            })
            .fold(0f32, f32::max);
        assert!(worst < 0.3, "worst column error {worst} levels");
    }

    #[test]
    fn dither_is_unbiased_and_breaks_up_banding() {
        // A flat value exactly between two 8-bit codes averages back to it.
        let v = 100.5 / 255.0;
        let mut sum = 0u64;
        let mut distinct = std::collections::BTreeSet::new();
        let n = 256 * 256;
        for i in 0..n {
            let q = quantize_u8_dither(v, i % 256, i / 256, 0, 7);
            sum += q as u64;
            distinct.insert(q);
        }
        let mean = sum as f64 / n as f64;
        assert!((mean - 100.5).abs() < 0.02, "mean {mean}");
        assert!(distinct.len() >= 2 && distinct.len() <= 3);
        // Noise stays within ±1 LSB.
        for i in 0..10_000u32 {
            let t = tpdf_noise(i, i * 7, 1, 3);
            assert!(t > -1.0 && t < 1.0);
        }
        // Deterministic.
        assert_eq!(
            quantize_u8_dither(0.3, 5, 9, 2, 1),
            quantize_u8_dither(0.3, 5, 9, 2, 1)
        );
    }
}
