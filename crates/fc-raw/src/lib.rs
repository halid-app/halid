//! `fc-raw`: RAW decoding to linear camera-native RGB (SPEC §8 stage 1).
//!
//! ```text
//! I_c = demosaic(raw − black) / (white − black)     unity white balance
//! ```
//!
//! Decoding uses [`rawler`] (pure Rust, LGPL-2.1). No camera tone curve and
//! no as-shot white balance are applied: stage 4 divides by the film base,
//! which cancels any per-channel gain (§8 note 1).
//!
//! * **Proxies** ([`Resolution::Proxy`]) use an n×n superpixel reduction:
//!   2×2 for Bayer, 3×3 for X-Trans. Each output pixel averages the samples
//!   of each colour inside its block.
//! * **Full resolution** ([`Resolution::Full`]) uses rawler's PPG demosaic
//!   for Bayer and its Markesteijn demosaic for X-Trans.
//!
//! Proxy and full-resolution images cover exactly the same sensor area, so
//! geometry in full-resolution pixels maps onto a proxy by `scale = 1/n`.
//! Pixels whose RAW value reaches [`DecodeOptions::clip_threshold`] of the
//! white level are flagged in the clip mask.

use std::path::Path;

use fc_core::color::{self, Mat3};
use fc_core::{LinearFrame, Mask, RgbImage};
use rawler::cfa::CFA;
use rawler::imgop::sensor::bayer::ppg::PPGDemosaic;
use rawler::imgop::sensor::xtrans::markesteijn::XTransMarkesteijnDemosaic;
use rawler::imgop::sensor::{Demosaic, SensorType};
use rawler::imgop::xyz::Illuminant;
use rawler::imgop::{Dim2, Point, Rect};
use rawler::pixarray::PixF32;
use rawler::rawimage::{RawImage, RawImageData, RawPhotometricInterpretation};

#[derive(Debug, thiserror::Error)]
pub enum RawError {
    #[error("rawler could not decode {path}: {message}")]
    Decode { path: String, message: String },
    #[error("unsupported RAW layout in {path}: {what}")]
    Unsupported { path: String, what: String },
}

pub type Result<T> = std::result::Result<T, RawError>;

/// Sensor layout of a decoded RAW.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sensor {
    Bayer,
    XTrans,
    /// Already demosaiced linear RGB (e.g. linear DNG).
    LinearRgb,
}

impl Sensor {
    /// Superpixel size for proxies.
    pub fn block(self) -> usize {
        match self {
            Sensor::Bayer | Sensor::LinearRgb => 2,
            Sensor::XTrans => 3,
        }
    }
}

/// Metadata of a decoded RAW.
#[derive(Clone, Debug, PartialEq)]
pub struct RawInfo {
    pub make: String,
    pub model: String,
    pub sensor: Sensor,
    /// CFA pattern name as reported by rawler (e.g. `RGGB`, 36 letters for
    /// X-Trans).
    pub cfa: String,
    /// Full-resolution size of the decoded image (after the default crop).
    pub width: usize,
    pub height: usize,
    pub bits_per_sample: usize,
    pub black_levels: Vec<f32>,
    pub white_levels: Vec<f32>,
    /// XYZ→camera matrix (DNG `ColorMatrix` convention), preferring the D65
    /// calibration.
    pub xyz_to_cam: Option<Mat3>,
    pub matrix_illuminant: Option<String>,
    /// Anything worth telling the user (missing matrix, etc.).
    pub notes: Vec<String>,
}

impl RawInfo {
    /// Stage-9 camera matrix `M_cam→2020`, or identity (with a note) when
    /// the file has no usable colour matrix.
    pub fn cam_to_rec2020(&self) -> Mat3 {
        self.xyz_to_cam.as_ref().and_then(color::camera_to_rec2020).unwrap_or(color::IDENTITY)
    }

    /// Camera-RGB luminance weights for the B&W path.
    pub fn luma_weights(&self) -> [f32; 3] {
        color::camera_luma_weights(&self.cam_to_rec2020())
    }

    pub fn source_info(&self) -> fc_core::SourceInfo {
        fc_core::SourceInfo { make: self.make.clone(), model: self.model.clone(), width: self.width, height: self.height }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// Superpixel proxy (1/2 or 1/3 linear size).
    Proxy,
    /// Full resolution, demosaiced.
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecodeOptions {
    pub resolution: Resolution,
    /// Normalised RAW value at or above which a sample counts as clipped.
    pub clip_threshold: f32,
    /// Markesteijn passes for X-Trans (1 or 3).
    pub xtrans_passes: usize,
}

impl Default for DecodeOptions {
    fn default() -> Self {
        Self { resolution: Resolution::Proxy, clip_threshold: 0.98, xtrans_passes: 1 }
    }
}

impl DecodeOptions {
    pub fn proxy() -> Self {
        Self::default()
    }

    pub fn full() -> Self {
        Self { resolution: Resolution::Full, ..Self::default() }
    }
}

/// A decoded frame: stage-1 output plus metadata.
#[derive(Clone, Debug)]
pub struct Decoded {
    pub frame: LinearFrame,
    pub info: RawInfo,
}

/// Decode a RAW file (stage 1).
pub fn decode_file(path: &Path, opts: &DecodeOptions) -> Result<Decoded> {
    let raw = load(path)?;
    decode_raw_image(&raw, opts).map_err(|e| match e {
        RawError::Unsupported { what, .. } => RawError::Unsupported { path: path.display().to_string(), what },
        other => other,
    })
}

/// Decode only far enough to read metadata. (rawler decodes the image data
/// too; there is no cheaper metadata-only path for every format.)
pub fn probe_file(path: &Path) -> Result<RawInfo> {
    let raw = load(path)?;
    let layout = Layout::of(&raw).map_err(|what| RawError::Unsupported { path: path.display().to_string(), what })?;
    Ok(info(&raw, &layout))
}

fn load(path: &Path) -> Result<RawImage> {
    let p = path.to_path_buf();
    // rawler panics on some malformed or unimplemented inputs; report those
    // as decode errors instead of taking the whole batch down.
    std::panic::catch_unwind(move || rawler::decode_file(&p))
        .map_err(|panic| RawError::Decode { path: path.display().to_string(), message: panic_message(panic) })?
        .map_err(|e| RawError::Decode { path: path.display().to_string(), message: e.to_string() })
}

fn panic_message(panic: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = panic.downcast_ref::<&str>() {
        format!("decoder panicked: {s}")
    } else if let Some(s) = panic.downcast_ref::<String>() {
        format!("decoder panicked: {s}")
    } else {
        "decoder panicked".to_string()
    }
}

/// Resolved sensor layout and crop.
struct Layout {
    sensor: Sensor,
    cfa: Option<CFA>,
    /// Crop in RAW pixels, aligned to the superpixel grid and a multiple of
    /// the block size in both dimensions.
    crop: Rect,
}

impl Layout {
    fn of(raw: &RawImage) -> std::result::Result<Layout, String> {
        if raw.fuji_rotation_width.is_some() {
            return Err("Fuji SuperCCD (45°-rotated) sensors are not supported".into());
        }
        let (sensor, cfa) = match &raw.photometric {
            RawPhotometricInterpretation::Cfa(config) => {
                if !config.cfa.is_rgb() {
                    return Err(format!("CFA pattern {} is not a 3-colour RGB pattern", config.cfa.name));
                }
                let sensor = match config.sensor {
                    SensorType::Bayer => Sensor::Bayer,
                    SensorType::Xtrans => Sensor::XTrans,
                };
                (sensor, Some(config.cfa.clone()))
            }
            RawPhotometricInterpretation::LinearRaw if raw.cpp == 3 => (Sensor::LinearRgb, None),
            RawPhotometricInterpretation::LinearRaw => return Err(format!("linear RAW with {} samples per pixel", raw.cpp)),
            RawPhotometricInterpretation::BlackIsZero => return Err("monochrome sensors are not supported".into()),
        };
        let full = Rect::new(Point::new(0, 0), Dim2::new(raw.width, raw.height));
        let area = raw.crop_area.or(raw.active_area).unwrap_or(full);
        let n = sensor.block();
        let (ox, oy) = match (&cfa, sensor) {
            (Some(cfa), Sensor::XTrans) => xtrans_phase(cfa).ok_or("no 3×3 X-Trans phase with all three colours in every block")?,
            _ => (0, 0),
        };
        // Round the origin up onto the superpixel grid, then trim the size to
        // whole blocks.
        let align = |v: usize, phase: usize| v + (n - (v + n - phase % n) % n) % n;
        let x0 = align(area.p.x, ox);
        let y0 = align(area.p.y, oy);
        let x1 = (area.p.x + area.d.w).min(raw.width);
        let y1 = (area.p.y + area.d.h).min(raw.height);
        if x1 <= x0 + n || y1 <= y0 + n {
            return Err("crop area is empty".into());
        }
        let w = (x1 - x0) / n * n;
        let h = (y1 - y0) / n * n;
        Ok(Layout { sensor, cfa, crop: Rect::new(Point::new(x0, y0), Dim2::new(w, h)) })
    }
}

/// For X-Trans, find the offset (ox, oy) of the 3×3 block grid such that
/// every block of the 6×6 period contains R, G and B, preferring the phase
/// with the most balanced blocks (2 R, 5 G, 2 B with green in the centre).
fn xtrans_phase(cfa: &CFA) -> Option<(usize, usize)> {
    let mut best: Option<((usize, usize), usize)> = None;
    for oy in 0..3 {
        for ox in 0..3 {
            let mut worst = usize::MAX;
            for by in 0..2 {
                for bx in 0..2 {
                    let mut count = [0usize; 3];
                    for dy in 0..3 {
                        for dx in 0..3 {
                            count[cfa.color_at(oy + 3 * by + dy, ox + 3 * bx + dx)] += 1;
                        }
                    }
                    worst = worst.min(*count.iter().min().unwrap());
                }
            }
            if worst > 0 && best.is_none_or(|(_, w)| worst > w) {
                best = Some(((ox, oy), worst));
            }
        }
    }
    best.map(|(p, _)| p)
}

fn info(raw: &RawImage, layout: &Layout) -> RawInfo {
    let mut notes = Vec::new();
    let (xyz_to_cam, matrix_illuminant) = match pick_matrix(raw) {
        Some((m, ill)) => (Some(m), Some(ill)),
        None => {
            notes.push("no colour matrix in file; using identity for the camera matrix".to_string());
            (None, None)
        }
    };
    if let Some(ill) = &matrix_illuminant {
        if ill != "D65" {
            notes.push(format!("no D65 colour matrix; using the {ill} calibration"));
        }
    }
    RawInfo {
        make: if raw.clean_make.is_empty() { raw.make.clone() } else { raw.clean_make.clone() },
        model: if raw.clean_model.is_empty() { raw.model.clone() } else { raw.clean_model.clone() },
        sensor: layout.sensor,
        cfa: layout.cfa.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| "linear".into()),
        width: layout.crop.d.w,
        height: layout.crop.d.h,
        bits_per_sample: raw.bps,
        black_levels: raw.blacklevel.as_vec(),
        white_levels: raw.whitelevel.as_vec(),
        xyz_to_cam,
        matrix_illuminant,
        notes,
    }
}

/// XYZ→camera matrix, D65 first. SPEC: §8 stage 9 takes "the camera
/// matrix" from the RAW metadata; when only another calibration illuminant
/// is present we use it unadapted (the film dyes are not colorimetric
/// anyway, §8 note 9) and say so.
fn pick_matrix(raw: &RawImage) -> Option<(Mat3, String)> {
    let order = [Illuminant::D65, Illuminant::D55, Illuminant::D50, Illuminant::D75, Illuminant::Daylight, Illuminant::A];
    let pick = order
        .iter()
        .find_map(|ill| raw.color_matrix.get(ill).map(|m| (m.clone(), *ill)))
        .or_else(|| raw.color_matrix.iter().next().map(|(ill, m)| (m.clone(), *ill)))?;
    let (m, ill) = pick;
    if m.len() < 9 {
        return None;
    }
    let mat = [
        [m[0] as f64, m[1] as f64, m[2] as f64],
        [m[3] as f64, m[4] as f64, m[5] as f64],
        [m[6] as f64, m[7] as f64, m[8] as f64],
    ];
    if mat.iter().flatten().all(|v| *v == 0.0) {
        return None;
    }
    Some((mat, format!("{ill:?}")))
}

/// Normalised mosaic `(raw − black)/(white − black)` for the whole sensor,
/// plus the per-sample clip flag. Values are not clamped at 0: averaging
/// keeps noise in the dense (dark) parts of a negative unbiased.
struct Mosaic {
    data: Vec<f32>,
    clipped: Vec<bool>,
    width: usize,
    height: usize,
    cpp: usize,
}

fn normalise(raw: &RawImage, clip_threshold: f32) -> Mosaic {
    let (w, h, cpp) = (raw.width, raw.height, raw.cpp);
    let bl = &raw.blacklevel;
    let black = bl.as_vec();
    let white = raw.whitelevel.as_vec();
    let (bw, bh, bcpp) = (bl.width.max(1), bl.height.max(1), bl.cpp.max(1));
    let cfa = match &raw.photometric {
        RawPhotometricInterpretation::Cfa(c) => Some(c.cfa.clone()),
        _ => None,
    };
    let black_at = |row: usize, col: usize, s: usize| -> f32 {
        let idx = ((row % bh) * bw + (col % bw)) * bcpp + s.min(bcpp - 1);
        black.get(idx).copied().unwrap_or(black[0])
    };
    let white_at = |row: usize, col: usize, s: usize| -> f32 {
        if cpp == 1 {
            if let Some(cfa) = &cfa {
                if white.len() == cfa.width * cfa.height && white.len() > 1 {
                    return white[(row % cfa.height) * cfa.width + (col % cfa.width)];
                }
            }
            white[0]
        } else {
            white.get(s).copied().unwrap_or(white[0])
        }
    };
    let src: Vec<f32> = match &raw.data {
        RawImageData::Integer(d) => d.iter().map(|&v| v as f32).collect(),
        RawImageData::Float(d) => d.clone(),
    };
    let mut data = vec![0f32; w * h * cpp];
    let mut clipped = vec![false; w * h * cpp];
    use rayon::prelude::*;
    data.par_chunks_mut(w * cpp).zip(clipped.par_chunks_mut(w * cpp)).enumerate().for_each(|(row, (out, clip))| {
        let line = &src[row * w * cpp..(row + 1) * w * cpp];
        for col in 0..w {
            for s in 0..cpp {
                let i = col * cpp + s;
                let b = black_at(row, col, s);
                let range = (white_at(row, col, s) - b).max(1e-6);
                let v = (line[i] - b) / range;
                out[i] = v;
                clip[i] = v >= clip_threshold;
            }
        }
    });
    Mosaic { data, clipped, width: w, height: h, cpp }
}

/// Decode an already loaded [`RawImage`].
pub fn decode_raw_image(raw: &RawImage, opts: &DecodeOptions) -> Result<Decoded> {
    let layout = Layout::of(raw).map_err(|what| RawError::Unsupported { path: String::new(), what })?;
    let info = info(raw, &layout);
    let mosaic = normalise(raw, opts.clip_threshold);
    let n = layout.sensor.block();
    let frame = match (layout.sensor, opts.resolution) {
        (Sensor::LinearRgb, Resolution::Proxy) => {
            let (img, mask) = box_reduce_rgb(&mosaic, layout.crop, n);
            LinearFrame::new(img, Some(mask), 1.0 / n as f32)
        }
        (Sensor::LinearRgb, Resolution::Full) => {
            let (img, mask) = crop_rgb(&mosaic, layout.crop);
            LinearFrame::new(img, Some(mask), 1.0)
        }
        (_, Resolution::Proxy) => {
            let cfa = layout.cfa.as_ref().expect("CFA sensor");
            let (img, mask) = superpixel(&mosaic, cfa, layout.crop, n);
            LinearFrame::new(img, Some(mask), 1.0 / n as f32)
        }
        (sensor, Resolution::Full) => {
            let config = match &raw.photometric {
                RawPhotometricInterpretation::Cfa(c) => c,
                _ => unreachable!("CFA sensor"),
            };
            let pixels = PixF32::new_with(mosaic.data.clone(), mosaic.width, mosaic.height);
            let rgb = match sensor {
                Sensor::Bayer => PPGDemosaic::new().demosaic(&pixels, &config.cfa, &config.colors, layout.crop),
                Sensor::XTrans => {
                    XTransMarkesteijnDemosaic::new(opts.xtrans_passes).demosaic(&pixels, &config.cfa, &config.colors, layout.crop)
                }
                Sensor::LinearRgb => unreachable!(),
            };
            let radius = if sensor == Sensor::XTrans { 2 } else { 1 };
            let mask = crop_mask_dilated(&mosaic, layout.crop, radius);
            let img = RgbImage::from_vec(rgb.width, rgb.height, rgb.data);
            LinearFrame::new(img, Some(mask), 1.0)
        }
    };
    Ok(Decoded { frame, info })
}

/// n×n superpixel reduction of a CFA mosaic over `crop`.
fn superpixel(m: &Mosaic, cfa: &CFA, crop: Rect, n: usize) -> (RgbImage, Mask) {
    use rayon::prelude::*;
    let (ow, oh) = (crop.d.w / n, crop.d.h / n);
    // Per-position colour and weight for one block, which repeats because
    // the crop origin is aligned to the pattern.
    let rows: Vec<(Vec<[f32; 3]>, Vec<bool>)> = (0..oh)
        .into_par_iter()
        .map(|by| {
            let mut px = Vec::with_capacity(ow);
            let mut mk = Vec::with_capacity(ow);
            for bx in 0..ow {
                let mut sum = [0f32; 3];
                let mut cnt = [0u32; 3];
                let mut clip = false;
                for dy in 0..n {
                    let row = crop.p.y + by * n + dy;
                    for dx in 0..n {
                        let col = crop.p.x + bx * n + dx;
                        let i = row * m.width + col;
                        let c = cfa.color_at(row, col);
                        sum[c] += m.data[i];
                        cnt[c] += 1;
                        clip |= m.clipped[i];
                    }
                }
                px.push([0, 1, 2].map(|c| if cnt[c] > 0 { sum[c] / cnt[c] as f32 } else { 0.0 }));
                mk.push(clip);
            }
            (px, mk)
        })
        .collect();
    let mut data = Vec::with_capacity(ow * oh);
    let mut mask = Vec::with_capacity(ow * oh);
    for (p, k) in rows {
        data.extend(p);
        mask.extend(k);
    }
    (RgbImage::from_vec(ow, oh, data), Mask::from_vec(ow, oh, mask))
}

/// n×n box average of already-RGB data (linear DNG proxies).
fn box_reduce_rgb(m: &Mosaic, crop: Rect, n: usize) -> (RgbImage, Mask) {
    let (ow, oh) = (crop.d.w / n, crop.d.h / n);
    let mut data = Vec::with_capacity(ow * oh);
    let mut mask = Vec::with_capacity(ow * oh);
    for by in 0..oh {
        for bx in 0..ow {
            let mut sum = [0f32; 3];
            let mut clip = false;
            for dy in 0..n {
                for dx in 0..n {
                    let i = ((crop.p.y + by * n + dy) * m.width + crop.p.x + bx * n + dx) * m.cpp;
                    for (c, s) in sum.iter_mut().enumerate() {
                        *s += m.data[i + c];
                        clip |= m.clipped[i + c];
                    }
                }
            }
            data.push(sum.map(|s| s / (n * n) as f32));
            mask.push(clip);
        }
    }
    (RgbImage::from_vec(ow, oh, data), Mask::from_vec(ow, oh, mask))
}

fn crop_rgb(m: &Mosaic, crop: Rect) -> (RgbImage, Mask) {
    let mut data = Vec::with_capacity(crop.d.w * crop.d.h);
    let mut mask = Vec::with_capacity(crop.d.w * crop.d.h);
    for y in 0..crop.d.h {
        for x in 0..crop.d.w {
            let i = ((crop.p.y + y) * m.width + crop.p.x + x) * m.cpp;
            data.push([m.data[i], m.data[i + 1], m.data[i + 2]]);
            mask.push(m.clipped[i] || m.clipped[i + 1] || m.clipped[i + 2]);
        }
    }
    (RgbImage::from_vec(crop.d.w, crop.d.h, data), Mask::from_vec(crop.d.w, crop.d.h, mask))
}

/// Clip mask over `crop`, dilated by `r` so demosaiced pixels next to a
/// clipped sample are flagged too.
fn crop_mask_dilated(m: &Mosaic, crop: Rect, r: usize) -> Mask {
    let mut mask = Mask::none(crop.d.w, crop.d.h);
    for y in 0..crop.d.h {
        let row = (crop.p.y + y) * m.width + crop.p.x;
        mask.data[y * crop.d.w..(y + 1) * crop.d.w].copy_from_slice(&m.clipped[row..row + crop.d.w]);
    }
    fc_core::base::dilate(&mask, r)
}

#[cfg(test)]
mod tests {
    use super::*;

    const XTRANS: &str = "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG";

    #[test]
    fn xtrans_phase_of_the_standard_pattern() {
        let cfa = CFA::new(XTRANS);
        assert_eq!(cfa.width, 6);
        let (ox, oy) = xtrans_phase(&cfa).unwrap();
        for by in 0..2 {
            for bx in 0..2 {
                let mut count = [0; 3];
                for dy in 0..3 {
                    for dx in 0..3 {
                        count[cfa.color_at(oy + 3 * by + dy, ox + 3 * bx + dx)] += 1;
                    }
                }
                assert_eq!(count, [2, 5, 2], "block {bx},{by} at phase {ox},{oy}");
            }
        }
        // A shifted pattern still finds a valid phase.
        assert!(xtrans_phase(&cfa.shift(1, 2)).is_some());
    }

    fn mosaic_from(rgb: &[[f32; 3]], w: usize, h: usize, cfa: &CFA) -> Mosaic {
        let data: Vec<f32> = (0..w * h).map(|i| rgb[i][cfa.color_at(i / w, i % w)]).collect();
        let clipped = data.iter().map(|&v| v >= 0.98).collect();
        Mosaic { data, clipped, width: w, height: h, cpp: 1 }
    }

    #[test]
    fn superpixel_recovers_flat_colour_for_bayer_and_xtrans() {
        for (pattern, n) in [("RGGB", 2), ("GBRG", 2), (XTRANS, 3)] {
            let cfa = CFA::new(pattern);
            let (w, h) = (36, 24);
            let colour = [0.4, 0.2, 0.1];
            let m = mosaic_from(&vec![colour; w * h], w, h, &cfa);
            let (img, mask) = superpixel(&m, &cfa, Rect::new(Point::new(0, 0), Dim2::new(w, h)), n);
            assert_eq!((img.width, img.height), (w / n, h / n));
            assert_eq!(mask.count(), 0);
            for p in &img.data {
                for c in 0..3 {
                    assert!((p[c] - colour[c]).abs() < 1e-6, "{pattern}: {p:?}");
                }
            }
        }
    }

    #[test]
    fn superpixel_flags_blocks_with_a_clipped_sample() {
        let cfa = CFA::new("RGGB");
        let (w, h) = (8, 8);
        let mut rgb = vec![[0.5, 0.5, 0.5]; w * h];
        rgb[3 * w + 5] = [1.0, 1.0, 1.0];
        let m = mosaic_from(&rgb, w, h, &cfa);
        let (_, mask) = superpixel(&m, &cfa, Rect::new(Point::new(0, 0), Dim2::new(w, h)), 2);
        assert_eq!(mask.count(), 1);
        assert!(*mask.get(2, 1));
    }
}
