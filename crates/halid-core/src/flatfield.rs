//! Stage 2: flat-field correction (FR-LENS-01) and flat validation
//! (FR-LENS-03).
//!
//! ```text
//! I'_c = I_c / F̂_c,   F̂_c = blur(flat_c) / mean(blur(flat_c))
//! ```
//!
//! The flat is reduced to a coarse grid of per-cell medians, blurred with a
//! Gaussian, normalised per channel and then sampled bilinearly in
//! normalised image coordinates. Because the gain map lives in normalised
//! coordinates, one flat serves proxies and full-resolution exports alike.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::image::{median_in_place, Mask, RgbImage};

/// Low-pass parameters.
///
/// SPEC: FR-LENS-01 asks for a low-pass blur "so dust and texture on the
/// light source don't imprint" but gives no radius or method. We reduce the
/// flat to a 128-cell long edge (≈ 47 px cells on a 6000 px frame) using the
/// per-cell **median**, then blur with σ = 1.5 cells. The median rejects any
/// dust speck covering less than half a cell outright (a mean would only
/// dilute it), and for a smooth falloff it equals the cell-centre value, so
/// vignetting is still followed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlatFieldParams {
    pub grid_long_edge: usize,
    pub sigma_cells: f32,
}

impl Default for FlatFieldParams {
    fn default() -> Self {
        Self {
            grid_long_edge: 128,
            sigma_cells: 1.5,
        }
    }
}

/// Exposure statistics of the flat, for validation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlatStats {
    /// Peak of the blurred flat per channel, as a fraction of full scale.
    pub peak: [f32; 3],
    /// Mean of the blurred flat per channel.
    pub mean: [f32; 3],
    /// Fraction of pixels flagged as clipped in the RAW.
    pub clipped_fraction: f32,
    /// Dimensions of the decoded flat at full resolution.
    pub full_width: usize,
    pub full_height: usize,
}

/// The normalised gain map `F̂`.
#[derive(Clone, Debug, PartialEq)]
pub struct FlatField {
    pub grid_w: usize,
    pub grid_h: usize,
    /// `F̂` at cell centres, row-major.
    pub gain: Vec<[f32; 3]>,
    pub stats: FlatStats,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum FlatFieldError {
    #[error("flat-field image is empty")]
    Empty,
    /// Narrower or lower than the gain map's grid, which needs two cells
    /// a side and a pixel a cell.
    #[error("flat-field image is too small: {width}×{height} pixels")]
    TooSmall { width: usize, height: usize },
    #[error("flat-field channel {0} has no signal")]
    NoSignal(usize),
}

impl FlatField {
    /// Build `F̂` from a decoded linear flat (stage 1 output). `full_size` is
    /// the flat's full-resolution size, used to validate it against the roll.
    pub fn from_linear(
        img: &RgbImage,
        clipped: Option<&Mask>,
        full_size: (usize, usize),
        params: FlatFieldParams,
    ) -> Result<FlatField, FlatFieldError> {
        let (w, h) = (img.width, img.height);
        if w == 0 || h == 0 {
            return Err(FlatFieldError::Empty);
        }
        if w < 2 || h < 2 {
            return Err(FlatFieldError::TooSmall {
                width: w,
                height: h,
            });
        }
        let long = w.max(h) as f64;
        let cells = params.grid_long_edge.max(4) as f64;
        let grid_w = ((w as f64 / long * cells).round() as usize).clamp(2, w);
        let grid_h = ((h as f64 / long * cells).round() as usize).clamp(2, h);

        // Reduce to cells with a per-cell median.
        let grid: Vec<[f32; 3]> = (0..grid_h * grid_w)
            .into_par_iter()
            .map(|cell| {
                let (gx, gy) = (cell % grid_w, cell / grid_w);
                let y0 = gy * h / grid_h;
                let y1 = ((gy + 1) * h / grid_h).max(y0 + 1);
                let x0 = gx * w / grid_w;
                let x1 = ((gx + 1) * w / grid_w).max(x0 + 1);
                let mut values: Vec<f32> = Vec::with_capacity((x1 - x0) * (y1 - y0));
                let mut out = [0f32; 3];
                for (c, slot) in out.iter_mut().enumerate() {
                    values.clear();
                    for y in y0..y1 {
                        values.extend(img.data[y * w + x0..y * w + x1].iter().map(|p| p[c]));
                    }
                    *slot = median_in_place(&mut values).unwrap_or(0.0);
                }
                out
            })
            .collect();

        let blurred = gaussian_blur_grid(&grid, grid_w, grid_h, params.sigma_cells);

        let mut mean = [0f64; 3];
        let mut peak = [0f32; 3];
        for p in &blurred {
            for c in 0..3 {
                mean[c] += p[c] as f64;
                peak[c] = peak[c].max(p[c]);
            }
        }
        let mean = mean.map(|m| (m / blurred.len() as f64) as f32);
        for (c, &m) in mean.iter().enumerate() {
            if m.is_nan() || m <= 0.0 {
                return Err(FlatFieldError::NoSignal(c));
            }
        }
        let gain = blurred
            .iter()
            .map(|p| [p[0] / mean[0], p[1] / mean[1], p[2] / mean[2]])
            .collect();
        let clipped_fraction = clipped
            .map(|m| m.count() as f32 / m.len().max(1) as f32)
            .unwrap_or(0.0);
        Ok(FlatField {
            grid_w,
            grid_h,
            gain,
            stats: FlatStats {
                peak,
                mean,
                clipped_fraction,
                full_width: full_size.0,
                full_height: full_size.1,
            },
        })
    }

    /// `F̂` at normalised coordinates (`u`, `v` in [0, 1] across the frame).
    /// Bilinear between cell centres, linearly extrapolated over the outer
    /// half cell so the corners keep their falloff.
    #[inline]
    pub fn gain_at(&self, u: f32, v: f32) -> [f32; 3] {
        let gx = u * self.grid_w as f32 - 0.5;
        let gy = v * self.grid_h as f32 - 0.5;
        let x0 = (gx.floor() as isize).clamp(0, self.grid_w as isize - 2) as usize;
        let y0 = (gy.floor() as isize).clamp(0, self.grid_h as isize - 2) as usize;
        let fx = gx - x0 as f32;
        let fy = gy - y0 as f32;
        let g = |x: usize, y: usize| self.gain[y * self.grid_w + x];
        let (a, b, c, d) = (g(x0, y0), g(x0 + 1, y0), g(x0, y0 + 1), g(x0 + 1, y0 + 1));
        let mut out = [0f32; 3];
        for ch in 0..3 {
            let top = a[ch] + (b[ch] - a[ch]) * fx;
            let bot = c[ch] + (d[ch] - c[ch]) * fx;
            out[ch] = (top + (bot - top) * fy).max(1e-3);
        }
        out
    }

    /// Stage 2, in place: `I' = I / F̂`.
    pub fn apply(&self, img: &mut RgbImage) {
        let (w, h) = (img.width, img.height);
        img.data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            let v = (y as f32 + 0.5) / h as f32;
            for (x, p) in row.iter_mut().enumerate() {
                let u = (x as f32 + 0.5) / w as f32;
                let g = self.gain_at(u, v);
                for c in 0..3 {
                    p[c] /= g[c];
                }
            }
        });
    }
}

/// Separable Gaussian on the coarse grid with odd (point) reflection at the
/// borders: `f(−k) = 2·f(0) − f(k)`. Odd reflection keeps a linear gradient
/// linear under the blur, so the falloff at the frame edge is not pulled
/// towards the centre value.
fn gaussian_blur_grid(grid: &[[f32; 3]], w: usize, h: usize, sigma: f32) -> Vec<[f32; 3]> {
    if sigma <= 0.0 {
        return grid.to_vec();
    }
    let radius = (3.0 * sigma).ceil() as isize;
    let kernel: Vec<f32> = (-radius..=radius)
        .map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let ksum: f32 = kernel.iter().sum();
    let kernel: Vec<f32> = kernel.iter().map(|k| k / ksum).collect();

    // Along the rows, then down the columns.
    let rows = blur_pass(grid, &kernel, h, w, |y, x| y * w + x);
    blur_pass(&rows, &kernel, w, h, |x, y| y * w + x)
}

/// One pass of the blur over `lines` lines of `n` values, value `i` of line
/// `l` at `at(l, i)`.
fn blur_pass(
    src: &[[f32; 3]],
    kernel: &[f32],
    lines: usize,
    n: usize,
    at: impl Fn(usize, usize) -> usize,
) -> Vec<[f32; 3]> {
    let radius = (kernel.len() / 2) as isize;
    let mut out = vec![[0f32; 3]; src.len()];
    for l in 0..lines {
        let line = |i: usize| src[at(l, i)];
        for i in 0..n {
            let mut acc = [0f32; 3];
            for (k, &kv) in kernel.iter().enumerate() {
                let s = reflected(line, n, i as isize + k as isize - radius);
                for c in 0..3 {
                    acc[c] += kv * s[c];
                }
            }
            out[at(l, i)] = acc;
        }
    }
    out
}

/// Value `i` of a line of `n`, reflected oddly about its ends past them.
fn reflected(line: impl Fn(usize) -> [f32; 3], n: usize, i: isize) -> [f32; 3] {
    let last = n as isize - 1;
    let (edge, inner) = if i < 0 {
        (0, (-i).min(last))
    } else if i > last {
        (last, (2 * last - i).max(0))
    } else {
        return line(i as usize);
    };
    let (edge, inner) = (line(edge as usize), line(inner as usize));
    [
        2.0 * edge[0] - inner[0],
        2.0 * edge[1] - inner[1],
        2.0 * edge[2] - inner[2],
    ]
}

/// Camera and size of an image, for matching a flat against a roll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceInfo {
    pub make: String,
    pub model: String,
    pub width: usize,
    pub height: usize,
}

/// FR-LENS-03 warnings. They never block conversion.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FlatWarning {
    /// This share of its pixels is clipped in the RAW.
    Clipped { fraction: f32 },
    /// Its brightest channel peaks at this share of full scale.
    Underexposed { brightest: f32 },
    /// Shot with another camera than the frames.
    CameraMismatch { flat: String, roll: String },
    /// The frames' size turned 90°.
    OrientationMismatch {
        flat: (usize, usize),
        roll: (usize, usize),
    },
    SizeMismatch {
        flat: (usize, usize),
        roll: (usize, usize),
    },
}

impl std::fmt::Display for FlatWarning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FlatWarning::Clipped { fraction } => {
                write!(f, "flat-field is clipped ({:.2}% of pixels); expose so the brightest channel sits just below clipping", fraction * 100.0)
            }
            FlatWarning::Underexposed { brightest } => write!(
                f,
                "flat-field is underexposed: brightest channel peaks at {:.0}% of full scale (want > {:.0}%)",
                brightest * 100.0,
                FLAT_MIN_PEAK * 100.0
            ),
            FlatWarning::CameraMismatch { flat, roll } => write!(f, "flat-field camera '{flat}' does not match roll camera '{roll}'"),
            FlatWarning::OrientationMismatch { flat, roll } => {
                write!(f, "flat-field is {}x{} but the roll is {}x{} (rotated?)", flat.0, flat.1, roll.0, roll.1)
            }
            FlatWarning::SizeMismatch { flat, roll } => {
                write!(f, "flat-field is {}x{} but the roll is {}x{}", flat.0, flat.1, roll.0, roll.1)
            }
        }
    }
}

/// FR-LENS-03: "brightest channel below about 25% of full scale".
pub const FLAT_MIN_PEAK: f32 = 0.25;
/// SPEC: FR-LENS-03 does not say how much clipping is too much. We warn
/// above 0.1% of pixels, which tolerates a few hot pixels.
pub const FLAT_MAX_CLIPPED: f32 = 0.001;

/// A flat-field's exposure alone (FR-LENS-03): clipped, or underexposed.
/// What a setup's flat is checked for without a roll to match.
pub fn validate_exposure(stats: &FlatStats) -> Vec<FlatWarning> {
    let mut out = Vec::new();
    if stats.clipped_fraction > FLAT_MAX_CLIPPED {
        out.push(FlatWarning::Clipped {
            fraction: stats.clipped_fraction,
        });
    }
    let brightest = stats.peak.iter().copied().fold(0.0, f32::max);
    if brightest < FLAT_MIN_PEAK {
        out.push(FlatWarning::Underexposed { brightest });
    }
    out
}

/// FR-LENS-03 checks: clipping, underexposure, camera, and image size or
/// orientation.
///
/// SPEC: the orientation check compares image dimensions only, so it
/// catches a flat and a roll whose frames are rotated relative to each
/// other (e.g. different crop modes or bodies), but **not** the same camera
/// turned 90° on the stand between the flat and the roll: the sensor
/// dimensions are identical then. The RAW orientation tag can't close that
/// gap reliably: rawler reports it only for DNG, and on a copy stand
/// pointing down the camera's orientation sensor is arbitrary. Detecting it
/// would need content (the falloff pattern of the roll itself).
pub fn validate_flat(
    flat: &FlatField,
    flat_info: &SourceInfo,
    roll_info: &SourceInfo,
) -> Vec<FlatWarning> {
    let mut out = validate_exposure(&flat.stats);
    let norm = |s: &str| s.trim().to_ascii_lowercase();
    if norm(&flat_info.make) != norm(&roll_info.make)
        || norm(&flat_info.model) != norm(&roll_info.model)
    {
        out.push(FlatWarning::CameraMismatch {
            flat: format!("{} {}", flat_info.make, flat_info.model),
            roll: format!("{} {}", roll_info.make, roll_info.model),
        });
    }
    let f = (flat_info.width, flat_info.height);
    let r = (roll_info.width, roll_info.height);
    if f != r {
        if (f.0, f.1) == (r.1, r.0) {
            out.push(FlatWarning::OrientationMismatch { flat: f, roll: r });
        } else {
            out.push(FlatWarning::SizeMismatch { flat: f, roll: r });
        }
    }
    out
}

/// Above this [`unevenness`], a file doesn't look like a flat-field.
///
/// SPEC: FR-IMP-02 says a flat-field candidate is "even and featureless"
/// without a measure. A flat's light falls off smoothly and its dust
/// averages away in the grid, which leaves well under 1%; a frame of film
/// has its picture, its rebate and the holder's edges, well over 5%.
pub const FLAT_CANDIDATE_MAX_UNEVENNESS: f32 = 0.03;

/// How far an image is from a smooth falloff, to find a folder's
/// flat-field (FR-IMP-02): its luminance, averaged over a grid of up to 48
/// cells on the long edge across the central 80%, against the best-fitting
/// quadratic surface. The RMS residual relative to the mean. `None` when
/// the image is too small or too dark to tell.
pub fn unevenness(img: &RgbImage) -> Option<f32> {
    const CELLS: usize = 48;
    let (w, h) = (img.width, img.height);
    let (x0, x1, y0, y1) = (w / 10, w - w / 10, h / 10, h - h / 10);
    let (cw, ch) = (x1 - x0, y1 - y0);
    let long = cw.max(ch);
    if cw < 4 || ch < 4 {
        return None;
    }
    let (gw, gh) = (
        (cw * CELLS / long).clamp(4, CELLS),
        (ch * CELLS / long).clamp(4, CELLS),
    );
    let mut cells = Vec::with_capacity(gw * gh);
    for gy in 0..gh {
        for gx in 0..gw {
            let (ax, bx) = (x0 + gx * cw / gw, x0 + (gx + 1) * cw / gw);
            let (ay, by) = (y0 + gy * ch / gh, y0 + (gy + 1) * ch / gh);
            let mut sum = 0.0f64;
            for y in ay..by {
                for x in ax..bx {
                    let p = img.get(x, y);
                    sum += (p[0] + p[1] + p[2]) as f64 / 3.0;
                }
            }
            let u = (gx as f64 + 0.5) / gw as f64 * 2.0 - 1.0;
            let v = (gy as f64 + 0.5) / gh as f64 * 2.0 - 1.0;
            cells.push((u, v, sum / ((bx - ax) * (by - ay)) as f64));
        }
    }
    let mean = cells.iter().map(|c| c.2).sum::<f64>() / cells.len() as f64;
    if mean < 0.02 {
        return None;
    }
    // Least squares for a + bu + cv + du² + euv + fv², by the normal equations.
    let terms = |u: f64, v: f64| [1.0, u, v, u * u, u * v, v * v];
    let mut a = [[0.0f64; 7]; 6];
    for &(u, v, l) in &cells {
        let t = terms(u, v);
        for i in 0..6 {
            for j in 0..6 {
                a[i][j] += t[i] * t[j];
            }
            a[i][6] += t[i] * l;
        }
    }
    let coef = solve6(a)?;
    let residual = cells
        .iter()
        .map(|&(u, v, l)| {
            (l - terms(u, v)
                .iter()
                .zip(&coef)
                .map(|(t, c)| t * c)
                .sum::<f64>())
            .powi(2)
        })
        .sum::<f64>();
    Some(((residual / cells.len() as f64).sqrt() / mean) as f32)
}

/// Gauss–Jordan elimination with partial pivoting on an augmented 6×7
/// system.
fn solve6(mut a: [[f64; 7]; 6]) -> Option<[f64; 6]> {
    for col in 0..6 {
        let pivot = (col..6).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, pivot);
        let p = a[col];
        for (i, row) in a.iter_mut().enumerate() {
            if i != col {
                let f = row[col] / p[col];
                for (x, px) in row.iter_mut().zip(&p) {
                    *x -= f * px;
                }
            }
        }
    }
    Some(std::array::from_fn(|i| a[i][6] / a[i][i]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::density::transmittance_to_density;
    use crate::synth::radial_falloff;

    fn falloff_image(w: usize, h: usize, level: [f32; 3], strength: f32) -> RgbImage {
        let data = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let v = radial_falloff(x, y, w, h, strength);
                // A slight left-to-right tilt from an uneven light panel.
                let tilt = 1.0 - 0.08 * (x as f32 / w as f32);
                [
                    level[0] * v * tilt,
                    level[1] * v * tilt,
                    level[2] * v * tilt,
                ]
            })
            .collect();
        RgbImage::from_vec(w, h, data)
    }

    #[test]
    fn a_smooth_falloff_is_even_and_a_picture_is_not() {
        let (w, h) = (160, 120);
        let flat = falloff_image(w, h, [0.9, 0.8, 0.7], 0.45);
        let even = unevenness(&flat).unwrap();
        assert!(even < FLAT_CANDIDATE_MAX_UNEVENNESS / 3.0, "a flat: {even}");
        // A flat with dust: a few dark specks barely move it.
        let mut dusty = flat.clone();
        for (x, y) in [(40, 30), (90, 70), (120, 50)] {
            *dusty.get_mut(x, y) = [0.1; 3];
        }
        assert!(unevenness(&dusty).unwrap() < FLAT_CANDIDATE_MAX_UNEVENNESS);
        // A picture: the same light through a negative with something on it.
        let mut picture = flat.clone();
        for y in 0..h {
            for x in 0..w {
                if (x / 20 + y / 30) % 2 == 0 {
                    let p = picture.get_mut(x, y);
                    *p = p.map(|v| v * 0.4);
                }
            }
        }
        assert!(unevenness(&picture).unwrap() > 5.0 * FLAT_CANDIDATE_MAX_UNEVENNESS);
        assert_eq!(
            unevenness(&RgbImage::new_filled(w, h, [0.001; 3])),
            None,
            "too dark to tell"
        );
    }

    #[test]
    fn removes_known_radial_falloff() {
        // §12: after flat-field correction, corner-to-centre density
        // difference < 0.01.
        let (w, h) = (1500, 1000);
        let flat_img = falloff_image(w, h, [0.9, 0.8, 0.7], 0.45);
        let flat =
            FlatField::from_linear(&flat_img, None, (w, h), FlatFieldParams::default()).unwrap();
        // A uniform negative (orange mask plus a mid density), lit the same way.
        let t = [0.30, 0.12, 0.05];
        let mut neg = falloff_image(w, h, t, 0.45);
        let before = corner_center_density_diff(&neg);
        assert!(
            before > 0.1,
            "the synthetic falloff is significant: {before}"
        );
        flat.apply(&mut neg);
        let after = corner_center_density_diff(&neg);
        assert!(after < 0.01, "corner-to-centre density difference {after}");
    }

    fn corner_center_density_diff(img: &RgbImage) -> f32 {
        let (w, h) = (img.width, img.height);
        let d = |x: usize, y: usize| img.get(x, y).map(transmittance_to_density);
        let centre = d(w / 2, h / 2);
        let mut worst = 0f32;
        for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
            let c = d(x, y);
            for ch in 0..3 {
                worst = worst.max((c[ch] - centre[ch]).abs());
            }
        }
        worst
    }

    #[test]
    fn dust_on_the_flat_does_not_imprint() {
        // A 3000 px proxy (6000 px sensor) with a 10 px dust speck at 40%
        // transmission (≈ 20 px at full resolution).
        let (w, h) = (3000, 2000);
        let mut flat_img = RgbImage::new_filled(w, h, [0.8, 0.8, 0.8]);
        for y in 995..1005 {
            for x in 1495..1505 {
                *flat_img.get_mut(x, y) = [0.32, 0.32, 0.32];
            }
        }
        let flat =
            FlatField::from_linear(&flat_img, None, (w, h), FlatFieldParams::default()).unwrap();
        let mut img = RgbImage::new_filled(w, h, [0.5, 0.5, 0.5]);
        flat.apply(&mut img);
        let spot = transmittance_to_density(img.get(1500, 1000)[1] / 0.5);
        assert!(spot.abs() < 0.002, "dust imprint {spot} density");
    }

    #[test]
    fn a_flat_too_small_for_its_grid_is_refused() {
        // A pixel wide: no two cells across (#252), refused rather than a panic.
        let thin = RgbImage::new_filled(1, 50, [0.5; 3]);
        assert_eq!(
            FlatField::from_linear(&thin, None, (2, 100), FlatFieldParams::default()),
            Err(FlatFieldError::TooSmall {
                width: 1,
                height: 50
            })
        );
        let low = RgbImage::new_filled(50, 1, [0.5; 3]);
        assert_eq!(
            FlatField::from_linear(&low, None, (100, 2), FlatFieldParams::default()),
            Err(FlatFieldError::TooSmall {
                width: 50,
                height: 1
            })
        );
        assert!(FlatField::from_linear(
            &RgbImage::new_filled(2, 2, [0.5; 3]),
            None,
            (4, 4),
            FlatFieldParams::default()
        )
        .is_ok());
    }

    #[test]
    fn gain_is_normalised_per_channel() {
        let img = falloff_image(600, 400, [0.9, 0.5, 0.2], 0.3);
        let flat =
            FlatField::from_linear(&img, None, (600, 400), FlatFieldParams::default()).unwrap();
        for c in 0..3 {
            let mean: f32 = flat.gain.iter().map(|g| g[c]).sum::<f32>() / flat.gain.len() as f32;
            assert!((mean - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn validation_warnings() {
        let img = RgbImage::new_filled(300, 200, [0.1, 0.15, 0.2]);
        let mut clipped = Mask::none(300, 200);
        clipped.data[..600].iter_mut().for_each(|m| *m = true);
        let flat = FlatField::from_linear(
            &img,
            Some(&clipped),
            (6000, 4000),
            FlatFieldParams::default(),
        )
        .unwrap();
        let fi = SourceInfo {
            make: "Nikon".into(),
            model: "D850".into(),
            width: 6000,
            height: 4000,
        };
        let same = validate_flat(&flat, &fi, &fi);
        assert!(same
            .iter()
            .any(|w| matches!(w, FlatWarning::Underexposed { .. })));
        assert!(same
            .iter()
            .any(|w| matches!(w, FlatWarning::Clipped { .. })));
        let rotated = SourceInfo {
            width: 4000,
            height: 6000,
            ..fi.clone()
        };
        assert!(validate_flat(&flat, &fi, &rotated)
            .iter()
            .any(|w| matches!(w, FlatWarning::OrientationMismatch { .. })));
        let other = SourceInfo {
            model: "Z7".into(),
            ..fi.clone()
        };
        assert!(validate_flat(&flat, &fi, &other)
            .iter()
            .any(|w| matches!(w, FlatWarning::CameraMismatch { .. })));

        let good = FlatField::from_linear(
            &RgbImage::new_filled(300, 200, [0.9, 0.7, 0.5]),
            None,
            (6000, 4000),
            FlatFieldParams::default(),
        )
        .unwrap();
        assert!(validate_flat(&good, &fi, &fi).is_empty());
    }
}
