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
        Self { grid_long_edge: 128, sigma_cells: 1.5 }
    }
}

/// Exposure statistics of the flat, for validation.
#[derive(Clone, Copy, Debug, PartialEq)]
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
        let gain = blurred.iter().map(|p| [p[0] / mean[0], p[1] / mean[1], p[2] / mean[2]]).collect();
        let clipped_fraction = clipped.map(|m| m.count() as f32 / m.len().max(1) as f32).unwrap_or(0.0);
        Ok(FlatField {
            grid_w,
            grid_h,
            gain,
            stats: FlatStats { peak, mean, clipped_fraction, full_width: full_size.0, full_height: full_size.1 },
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
    let kernel: Vec<f32> = (-radius..=radius).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
    let ksum: f32 = kernel.iter().sum();
    let kernel: Vec<f32> = kernel.iter().map(|k| k / ksum).collect();

    let sample = |line: &dyn Fn(usize) -> [f32; 3], n: usize, i: isize| -> [f32; 3] {
        let last = n as isize - 1;
        if i < 0 {
            let edge = line(0);
            let inner = line((-i).min(last) as usize);
            [2.0 * edge[0] - inner[0], 2.0 * edge[1] - inner[1], 2.0 * edge[2] - inner[2]]
        } else if i > last {
            let edge = line(last as usize);
            let inner = line((2 * last - i).max(0) as usize);
            [2.0 * edge[0] - inner[0], 2.0 * edge[1] - inner[1], 2.0 * edge[2] - inner[2]]
        } else {
            line(i as usize)
        }
    };

    let mut tmp = vec![[0f32; 3]; w * h];
    for y in 0..h {
        let line = |x: usize| grid[y * w + x];
        for x in 0..w {
            let mut acc = [0f32; 3];
            for (k, &kv) in kernel.iter().enumerate() {
                let s = sample(&line, w, x as isize + k as isize - radius);
                for c in 0..3 {
                    acc[c] += kv * s[c];
                }
            }
            tmp[y * w + x] = acc;
        }
    }
    let mut out = vec![[0f32; 3]; w * h];
    for x in 0..w {
        let line = |y: usize| tmp[y * w + x];
        for y in 0..h {
            let mut acc = [0f32; 3];
            for (k, &kv) in kernel.iter().enumerate() {
                let s = sample(&line, h, y as isize + k as isize - radius);
                for c in 0..3 {
                    acc[c] += kv * s[c];
                }
            }
            out[y * w + x] = acc;
        }
    }
    out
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
#[derive(Clone, Debug, PartialEq)]
pub enum FlatWarning {
    Clipped { fraction: f32 },
    Underexposed { brightest: f32 },
    CameraMismatch { flat: String, roll: String },
    OrientationMismatch { flat: (usize, usize), roll: (usize, usize) },
    SizeMismatch { flat: (usize, usize), roll: (usize, usize) },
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
/// would need content (the falloff pattern of the roll itself), which is
/// left for the scan-setup work in M2.
pub fn validate_flat(flat: &FlatField, flat_info: &SourceInfo, roll_info: &SourceInfo) -> Vec<FlatWarning> {
    let mut out = Vec::new();
    if flat.stats.clipped_fraction > FLAT_MAX_CLIPPED {
        out.push(FlatWarning::Clipped { fraction: flat.stats.clipped_fraction });
    }
    let brightest = flat.stats.peak.iter().copied().fold(0.0, f32::max);
    if brightest < FLAT_MIN_PEAK {
        out.push(FlatWarning::Underexposed { brightest });
    }
    let norm = |s: &str| s.trim().to_ascii_lowercase();
    if norm(&flat_info.make) != norm(&roll_info.make) || norm(&flat_info.model) != norm(&roll_info.model) {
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
                [level[0] * v * tilt, level[1] * v * tilt, level[2] * v * tilt]
            })
            .collect();
        RgbImage::from_vec(w, h, data)
    }

    #[test]
    fn removes_known_radial_falloff() {
        // §12: after flat-field correction, corner-to-centre density
        // difference < 0.01.
        let (w, h) = (1500, 1000);
        let flat_img = falloff_image(w, h, [0.9, 0.8, 0.7], 0.45);
        let flat = FlatField::from_linear(&flat_img, None, (w, h), FlatFieldParams::default()).unwrap();
        // A uniform negative (orange mask plus a mid density), lit the same way.
        let t = [0.30, 0.12, 0.05];
        let mut neg = falloff_image(w, h, t, 0.45);
        let before = corner_center_density_diff(&neg);
        assert!(before > 0.1, "the synthetic falloff is significant: {before}");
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
        let flat = FlatField::from_linear(&flat_img, None, (w, h), FlatFieldParams::default()).unwrap();
        let mut img = RgbImage::new_filled(w, h, [0.5, 0.5, 0.5]);
        flat.apply(&mut img);
        let spot = transmittance_to_density(img.get(1500, 1000)[1] / 0.5);
        assert!(spot.abs() < 0.002, "dust imprint {spot} density");
    }

    #[test]
    fn gain_is_normalised_per_channel() {
        let img = falloff_image(600, 400, [0.9, 0.5, 0.2], 0.3);
        let flat = FlatField::from_linear(&img, None, (600, 400), FlatFieldParams::default()).unwrap();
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
        let flat = FlatField::from_linear(&img, Some(&clipped), (6000, 4000), FlatFieldParams::default()).unwrap();
        let fi = SourceInfo { make: "Nikon".into(), model: "D850".into(), width: 6000, height: 4000 };
        let same = validate_flat(&flat, &fi, &fi);
        assert!(same.iter().any(|w| matches!(w, FlatWarning::Underexposed { .. })));
        assert!(same.iter().any(|w| matches!(w, FlatWarning::Clipped { .. })));
        let rotated = SourceInfo { width: 4000, height: 6000, ..fi.clone() };
        assert!(validate_flat(&flat, &fi, &rotated).iter().any(|w| matches!(w, FlatWarning::OrientationMismatch { .. })));
        let other = SourceInfo { model: "Z7".into(), ..fi.clone() };
        assert!(validate_flat(&flat, &fi, &other).iter().any(|w| matches!(w, FlatWarning::CameraMismatch { .. })));

        let good = FlatField::from_linear(&RgbImage::new_filled(300, 200, [0.9, 0.7, 0.5]), None, (6000, 4000), FlatFieldParams::default())
            .unwrap();
        assert!(validate_flat(&good, &fi, &fi).is_empty());
    }
}
