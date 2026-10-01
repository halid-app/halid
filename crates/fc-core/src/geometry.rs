//! Stage 3: geometry (§8, FR-GEO-*).
//!
//! M0 implements fine rotation, crop, 90° rotation and horizontal flip as a
//! single resample on linear data. The inverse mapping is written as a chain
//! of steps, output → source:
//!
//! ```text
//! output pixel → crop offset → fine rotation → perspective → distortion → source
//! ```
//!
//! Perspective (FR-LENS-04, P1) and radial distortion (FR-LENS-05, P1) are
//! identity hooks in [`InverseMap`] for now, and auto frame detection
//! (FR-GEO-01) will supply `quad`.
//!
//! Coordinates in [`Geometry`] are **full-resolution source pixels**
//! (uncropped, as decoded). A proxy passes its `scale` (proxy pixels per
//! full-resolution pixel) and everything is scaled on the fly.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::image::{Image, Mask, RgbImage};

/// Per-frame geometry, as stored in a variant file (§9.6).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct Geometry {
    /// Quarter turns clockwise (FR-GEO-03). Any integer; taken mod 4.
    ///
    /// SPEC: §9.6 shows `"rotate90": 0` without units. We read it as a count
    /// of 90° clockwise turns (`]` adds one, `[` subtracts one).
    pub rotate90: i32,
    /// Horizontal flip (FR-GEO-03), applied before `rotate90`.
    ///
    /// SPEC: the order of flip and 90° rotation is not specified; we flip
    /// first, i.e. the flip mirrors the film as scanned.
    pub flip: bool,
    /// Fine rotation in degrees, positive = clockwise (FR-GEO-04, ±10°).
    ///
    /// SPEC: the sign convention is not specified; clockwise-positive matches
    /// `rotate90`.
    pub fine_rotate: f32,
    /// Radial distortion k1 (FR-LENS-05, P1). **Not applied in M0**; a
    /// non-zero value produces a warning.
    pub k1: f32,
    /// Frame quadrilateral in source pixels, TL, TR, BR, BL (FR-GEO-01).
    /// `None` means the whole frame.
    ///
    /// SPEC: §9.6 does not say which coordinate frame `quad` is in. We use
    /// full-resolution source pixels (before rotation), which is what frame
    /// detection naturally produces. Until perspective correction lands
    /// (FR-LENS-04), the crop is an axis-aligned rectangle inside the quad
    /// after fine rotation about the quad's centre: x between the inner
    /// left/right corners, y between the inner top/bottom corners. That is
    /// not the largest possible rectangle; for a rotated full frame it loses
    /// about 0.1% of the area at 1° and about 12% at 10°.
    pub quad: Option<[[f32; 2]; 4]>,
}

/// Things M0 cannot apply yet; reported, never silently dropped.
#[derive(Clone, Debug, PartialEq)]
pub enum GeometryWarning {
    DistortionNotImplemented { k1: f32 },
}

impl std::fmt::Display for GeometryWarning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GeometryWarning::DistortionNotImplemented { k1 } => {
                write!(f, "radial distortion k1 = {k1} is not implemented in M0 and was ignored")
            }
        }
    }
}

/// The resolved inverse map for one image size.
#[derive(Clone, Debug, PartialEq)]
pub struct InverseMap {
    /// Output size before the 90° rotation.
    pub out_w: usize,
    pub out_h: usize,
    /// Output origin in the rotated frame (working pixels).
    origin: [f64; 2],
    /// Rotation centre (working pixels).
    centre: [f64; 2],
    cos: f64,
    sin: f64,
    /// True when the map is an integer-offset crop (no resampling needed).
    pub exact: Option<(usize, usize)>,
}

impl InverseMap {
    /// Source position (working pixels, continuous) of output pixel centre
    /// (`x + 0.5`, `y + 0.5`), before the 90° rotation and flip.
    #[inline]
    pub fn source_of(&self, x: usize, y: usize) -> [f64; 2] {
        // Crop offset.
        let px = self.origin[0] + x as f64 + 0.5;
        let py = self.origin[1] + y as f64 + 0.5;
        // Undo the fine rotation (rotating the image clockwise by θ means
        // sampling the source rotated counter-clockwise by θ).
        let dx = px - self.centre[0];
        let dy = py - self.centre[1];
        let sx = self.centre[0] + self.cos * dx + self.sin * dy;
        let sy = self.centre[1] - self.sin * dx + self.cos * dy;
        // Hook: perspective (FR-LENS-04) then distortion (FR-LENS-05) go here.
        [sx, sy]
    }
}

impl Geometry {
    pub fn warnings(&self) -> Vec<GeometryWarning> {
        let mut w = Vec::new();
        if self.k1 != 0.0 {
            w.push(GeometryWarning::DistortionNotImplemented { k1: self.k1 });
        }
        w
    }

    /// Quad in working pixels, defaulting to the whole image.
    fn quad_scaled(&self, src_w: usize, src_h: usize, scale: f64) -> [[f64; 2]; 4] {
        match self.quad {
            Some(q) => q.map(|p| [p[0] as f64 * scale, p[1] as f64 * scale]),
            None => {
                let (w, h) = (src_w as f64, src_h as f64);
                [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
            }
        }
    }

    /// Resolve the inverse map for a source of `src_w × src_h` working
    /// pixels at `scale` working pixels per full-resolution pixel.
    pub fn inverse_map(&self, src_w: usize, src_h: usize, scale: f32) -> InverseMap {
        let scale = scale as f64;
        let quad = self.quad_scaled(src_w, src_h, scale);
        let centre = [quad.iter().map(|p| p[0]).sum::<f64>() / 4.0, quad.iter().map(|p| p[1]).sum::<f64>() / 4.0];
        // The flip is applied to the resampled image, and mirroring reverses
        // the direction of a rotation. Resampling with −θ when flipped makes
        // "flip, then rotate clockwise by θ" hold as documented.
        let angle = if self.flip { -self.fine_rotate } else { self.fine_rotate };
        let theta = (angle as f64).to_radians();
        let (sin, cos) = theta.sin_cos();
        // Rotate the quad corners clockwise by θ about the centre (image
        // coordinates, y down), then take the inscribed axis-aligned box.
        let rot = |p: [f64; 2]| {
            let dx = p[0] - centre[0];
            let dy = p[1] - centre[1];
            [centre[0] + cos * dx - sin * dy, centre[1] + sin * dx + cos * dy]
        };
        let [tl, tr, br, bl] = quad.map(rot);
        let mut x0 = tl[0].max(bl[0]);
        let mut x1 = tr[0].min(br[0]);
        let mut y0 = tl[1].max(tr[1]);
        let mut y1 = bl[1].min(br[1]);
        if theta == 0.0 {
            // Keep inside the source.
            x0 = x0.max(0.0);
            y0 = y0.max(0.0);
            x1 = x1.min(src_w as f64);
            y1 = y1.min(src_h as f64);
        }
        let out_w = ((x1 - x0).floor().max(1.0)) as usize;
        let out_h = ((y1 - y0).floor().max(1.0)) as usize;
        let exact = if theta == 0.0 && x0.fract() == 0.0 && y0.fract() == 0.0 {
            Some((x0 as usize, y0 as usize))
        } else {
            None
        };
        InverseMap { out_w, out_h, origin: [x0, y0], centre, cos, sin, exact }
    }
}

/// Apply stage 3 to a linear image and its exclusion mask.
///
/// Output pixels whose source position falls outside the image, or whose
/// bilinear footprint touches an excluded pixel, are excluded.
pub fn apply(geometry: &Geometry, img: &RgbImage, excluded: &Mask, scale: f32) -> (RgbImage, Mask) {
    let map = geometry.inverse_map(img.width, img.height, scale);
    let (w, h) = (map.out_w, map.out_h);
    let (out, mask) = if let Some((ox, oy)) = map.exact {
        let w = w.min(img.width - ox.min(img.width));
        let h = h.min(img.height - oy.min(img.height));
        let mut data = Vec::with_capacity(w * h);
        let mut m = Vec::with_capacity(w * h);
        for y in 0..h {
            let start = (oy + y) * img.width + ox;
            data.extend_from_slice(&img.data[start..start + w]);
            m.extend_from_slice(&excluded.data[start..start + w]);
        }
        (RgbImage::from_vec(w, h, data), Mask::from_vec(w, h, m))
    } else {
        let rows: Vec<(Vec<[f32; 3]>, Vec<bool>)> = (0..h)
            .into_par_iter()
            .map(|y| {
                let mut row = Vec::with_capacity(w);
                let mut mrow = Vec::with_capacity(w);
                for x in 0..w {
                    let [sx, sy] = map.source_of(x, y);
                    let (p, m) = sample_bilinear(img, excluded, sx, sy);
                    row.push(p);
                    mrow.push(m);
                }
                (row, mrow)
            })
            .collect();
        let mut data = Vec::with_capacity(w * h);
        let mut m = Vec::with_capacity(w * h);
        for (r, mr) in rows {
            data.extend(r);
            m.extend(mr);
        }
        (RgbImage::from_vec(w, h, data), Mask::from_vec(w, h, m))
    };
    let flipped = if geometry.flip { (flip_h(&out), flip_h(&mask)) } else { (out, mask) };
    (rotate90(&flipped.0, geometry.rotate90), rotate90(&flipped.1, geometry.rotate90))
}

/// Like [`apply`], but takes ownership, so an identity geometry (the common
/// case until frame detection lands) costs no copy of a full-resolution
/// frame.
pub fn apply_owned(geometry: &Geometry, img: RgbImage, excluded: Mask, scale: f32) -> (RgbImage, Mask) {
    let map = geometry.inverse_map(img.width, img.height, scale);
    let identity = map.exact == Some((0, 0))
        && (map.out_w, map.out_h) == (img.width, img.height)
        && !geometry.flip
        && geometry.rotate90.rem_euclid(4) == 0;
    if identity {
        (img, excluded)
    } else {
        apply(geometry, &img, &excluded, scale)
    }
}

/// Bilinear sample at continuous source position (pixel centres at +0.5).
#[inline]
fn sample_bilinear(img: &RgbImage, excluded: &Mask, sx: f64, sy: f64) -> ([f32; 3], bool) {
    let (w, h) = (img.width as f64, img.height as f64);
    if !(sx >= 0.0 && sy >= 0.0 && sx <= w && sy <= h) {
        return ([0.0; 3], true);
    }
    let fx = (sx - 0.5).clamp(0.0, w - 1.0);
    let fy = (sy - 0.5).clamp(0.0, h - 1.0);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(img.width - 1);
    let y1 = (y0 + 1).min(img.height - 1);
    let tx = (fx - x0 as f64) as f32;
    let ty = (fy - y0 as f64) as f32;
    let idx = |x: usize, y: usize| y * img.width + x;
    let (a, b, c, d) = (img.data[idx(x0, y0)], img.data[idx(x1, y0)], img.data[idx(x0, y1)], img.data[idx(x1, y1)]);
    let mut p = [0f32; 3];
    for ch in 0..3 {
        let top = a[ch] + (b[ch] - a[ch]) * tx;
        let bot = c[ch] + (d[ch] - c[ch]) * tx;
        p[ch] = top + (bot - top) * ty;
    }
    let m = excluded.data[idx(x0, y0)]
        || (tx > 0.0 && excluded.data[idx(x1, y0)])
        || (ty > 0.0 && excluded.data[idx(x0, y1)])
        || (tx > 0.0 && ty > 0.0 && excluded.data[idx(x1, y1)]);
    (p, m)
}

pub fn flip_h<T: Copy>(img: &Image<T>) -> Image<T> {
    let mut data = Vec::with_capacity(img.data.len());
    for row in img.rows() {
        data.extend(row.iter().rev().copied());
    }
    Image::from_vec(img.width, img.height, data)
}

/// Rotate by `quarter_turns × 90°` clockwise (exact pixel permutation).
pub fn rotate90<T: Copy>(img: &Image<T>, quarter_turns: i32) -> Image<T> {
    let (w, h) = (img.width, img.height);
    match quarter_turns.rem_euclid(4) {
        0 => img.clone(),
        1 => {
            // Clockwise: out(x, y) = in(y, h − 1 − x); out is h × w.
            let mut data = Vec::with_capacity(w * h);
            for y in 0..w {
                for x in 0..h {
                    data.push(img.data[(h - 1 - x) * w + y]);
                }
            }
            Image::from_vec(h, w, data)
        }
        2 => Image::from_vec(w, h, img.data.iter().rev().copied().collect()),
        _ => {
            // Counter-clockwise: out(x, y) = in(w − 1 − y, x).
            let mut data = Vec::with_capacity(w * h);
            for y in 0..w {
                for x in 0..h {
                    data.push(img.data[x * w + (w - 1 - y)]);
                }
            }
            Image::from_vec(h, w, data)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(w: usize, h: usize) -> RgbImage {
        RgbImage::from_vec(w, h, (0..w * h).map(|i| [(i % w) as f32, (i / w) as f32, 1.0]).collect())
    }

    #[test]
    fn identity_is_exact() {
        let img = gradient(40, 30);
        let (out, m) = apply(&Geometry::default(), &img, &Mask::none(40, 30), 1.0);
        assert_eq!(out, img);
        assert_eq!(m.count(), 0);
    }

    #[test]
    fn owned_identity_is_a_move_and_matches_apply() {
        let img = gradient(40, 30);
        let ptr = img.data.as_ptr();
        let (out, _) = apply_owned(&Geometry::default(), img, Mask::none(40, 30), 1.0);
        assert_eq!(out.data.as_ptr(), ptr, "no copy");
        let g = Geometry { rotate90: 1, quad: Some([[5.0, 4.0], [25.0, 4.0], [25.0, 20.0], [5.0, 20.0]]), ..Default::default() };
        let img = gradient(40, 30);
        assert_eq!(apply_owned(&g, img.clone(), Mask::none(40, 30), 1.0), apply(&g, &img, &Mask::none(40, 30), 1.0));
    }

    #[test]
    fn integer_quad_crops_exactly() {
        let img = gradient(40, 30);
        let g = Geometry { quad: Some([[5.0, 4.0], [25.0, 4.0], [25.0, 20.0], [5.0, 20.0]]), ..Default::default() };
        let (out, _) = apply(&g, &img, &Mask::none(40, 30), 1.0);
        assert_eq!((out.width, out.height), (20, 16));
        assert_eq!(out.get(0, 0), &[5.0, 4.0, 1.0]);
        assert_eq!(out.get(19, 15), &[24.0, 19.0, 1.0]);
    }

    #[test]
    fn quad_scales_to_proxy() {
        let img = gradient(20, 15);
        let g = Geometry { quad: Some([[10.0, 8.0], [30.0, 8.0], [30.0, 24.0], [10.0, 24.0]]), ..Default::default() };
        let (out, _) = apply(&g, &img, &Mask::none(20, 15), 0.5);
        assert_eq!((out.width, out.height), (10, 8));
        assert_eq!(out.get(0, 0), &[5.0, 4.0, 1.0]);
    }

    #[test]
    fn rotate90_and_flip() {
        let img = Image::from_vec(3, 2, vec![1, 2, 3, 4, 5, 6]);
        // 1 2 3      cw:  4 1
        // 4 5 6           5 2
        //                 6 3
        assert_eq!(rotate90(&img, 1).data, vec![4, 1, 5, 2, 6, 3]);
        assert_eq!(rotate90(&img, -1).data, vec![3, 6, 2, 5, 1, 4]);
        assert_eq!(rotate90(&img, 2).data, vec![6, 5, 4, 3, 2, 1]);
        assert_eq!(rotate90(&rotate90(&img, 1), 3), img);
        assert_eq!(flip_h(&img).data, vec![3, 2, 1, 6, 5, 4]);
    }

    /// A 400×300 frame with a horizontal band tilted counter-clockwise by 2°
    /// (it rises to the right).
    fn ccw_tilted_band() -> RgbImage {
        let (w, h) = (400, 300);
        let theta = 2f64.to_radians();
        let (cx, cy) = (200.0, 150.0);
        let data = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f64 + 0.5 - cx, (i / w) as f64 + 0.5 - cy);
                let yr = x * theta.sin() + y * theta.cos();
                let v = if yr.abs() < 20.0 { 1.0 } else { 0.0 };
                [v, v, v]
            })
            .collect();
        RgbImage::from_vec(w, h, data)
    }

    /// The band is horizontal: the same rows are lit at the left and right.
    fn assert_band_is_level(out: &RgbImage) {
        let lit = |x: usize| (0..out.height).filter(|&y| out.get(x, y)[0] > 0.5).collect::<Vec<_>>();
        let (l, r) = (lit(10), lit(out.width - 10));
        assert!((l.len() as i64 - r.len() as i64).abs() <= 1);
        assert!((l[0] as i64 - r[0] as i64).abs() <= 1, "{:?} vs {:?}", l.first(), r.first());
    }

    #[test]
    fn fine_rotation_stays_inside_and_recovers_a_tilted_edge() {
        // Rotating clockwise by 2° straightens a 2° counter-clockwise tilt.
        let img = ccw_tilted_band();
        let (w, h) = (img.width, img.height);
        let g = Geometry { fine_rotate: 2.0, ..Default::default() };
        let (out, mask) = apply(&g, &img, &Mask::none(w, h), 1.0);
        assert!(out.width < w && out.height < h);
        assert_eq!(mask.count(), 0, "the inscribed crop never samples outside the source");
        assert_band_is_level(&out);
    }

    #[test]
    fn fine_rotation_keeps_its_direction_when_flipped() {
        // Scanned mirrored: after the flip, the band shows the same 2°
        // counter-clockwise tilt, so the same +2° (clockwise, as seen)
        // straightens it.
        let img = flip_h(&ccw_tilted_band());
        let g = Geometry { flip: true, fine_rotate: 2.0, ..Default::default() };
        let (out, _) = apply(&g, &img, &Mask::none(img.width, img.height), 1.0);
        assert_band_is_level(&out);
    }

    #[test]
    fn warns_on_k1() {
        let g = Geometry { k1: 0.02, ..Default::default() };
        assert_eq!(g.warnings().len(), 1);
        assert!(Geometry::default().warnings().is_empty());
    }

    #[test]
    fn serde_matches_spec_example() {
        let json = r#"{ "rotate90": 0, "flip": false, "fineRotate": -0.4, "k1": 0.0,
                        "quad": [[112, 96], [5890, 101], [5886, 3930], [108, 3925]] }"#;
        let g: Geometry = serde_json::from_str(json).unwrap();
        assert_eq!(g.fine_rotate, -0.4);
        assert_eq!(g.quad.unwrap()[2], [5886.0, 3930.0]);
    }
}
