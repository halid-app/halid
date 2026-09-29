//! Film base sampling (FR-CONV-02/03). The base is sampled on the stage-2
//! (flat-fielded) image in **uncropped** coordinates, because the rebate lies
//! outside the crop (§8, stage 3 note).
//!
//! Note on sensitivity: with auto levels, a per-channel error in the base is
//! a constant density offset that `Lo`/`Hi` absorb exactly, so `N` does not
//! depend on the base at all (see the `levels_absorb_base_error` test in
//! `pipeline`). The base matters for manual level overrides, the ε floor,
//! the B&W collapse, and for showing meaningful densities.

use crate::image::{median_rgb, Mask, PixelRect, RgbImage};

/// Per-channel median of the unclipped pixels in `rect` (the eyedropper,
/// FR-CONV-03: a region, never a single pixel).
pub fn sample_region(img: &RgbImage, excluded: Option<&Mask>, rect: PixelRect) -> Option<[f32; 3]> {
    let r = rect.clamp_to(img.width, img.height);
    let mut samples = Vec::with_capacity(r.area());
    for y in r.y..r.y + r.h {
        for x in r.x..r.x + r.w {
            let i = y * img.width + x;
            if excluded.is_some_and(|m| m.data[i]) {
                continue;
            }
            samples.push(img.data[i]);
        }
    }
    median_rgb(&samples)
}

/// Options for the automatic base estimate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoBaseOptions {
    /// Fraction of the (unclipped) candidate pixels, by brightness, that are
    /// taken as film base.
    pub brightest_fraction: f32,
    /// Pixels within this many pixels of a clipped pixel are ignored (the
    /// soft edges of sprocket holes and holder gaps).
    pub clip_margin: usize,
}

impl Default for AutoBaseOptions {
    fn default() -> Self {
        Self { brightest_fraction: 0.005, clip_margin: 2 }
    }
}

/// Automatic per-frame base sample.
///
/// SPEC: FR-CONV-02 samples "the unexposed rebate of each frame", which
/// needs frame detection (FR-GEO-01), and that is not part of M0. Until it
/// lands, the estimate is the per-channel median of the brightest
/// `brightest_fraction` of unclipped pixels, excluding pixels near clipping.
/// The clear rebate is the least dense film on the frame; when no rebate is
/// visible this picks the thinnest shadows (base + fog). When `rebate` is
/// given (the region outside the crop), only pixels there are considered.
/// Unclipped light leaking around the film would fool this heuristic; use
/// the eyedropper ([`sample_region`]) or a manual base in that case.
pub fn estimate_auto(img: &RgbImage, clipped: &Mask, rebate: Option<&Mask>, opts: AutoBaseOptions) -> Option<[f32; 3]> {
    let (w, h) = (img.width, img.height);
    let near_clip = dilate(clipped, opts.clip_margin);
    let mut candidates: Vec<(f32, usize)> = Vec::new();
    let stride = ((w * h) as f64 / 2_000_000.0).sqrt().floor().max(1.0) as usize;
    for y in (0..h).step_by(stride) {
        for x in (0..w).step_by(stride) {
            let i = y * w + x;
            if near_clip.data[i] || rebate.is_some_and(|r| !r.data[i]) {
                continue;
            }
            let p = img.data[i];
            if p.iter().all(|v| v.is_finite() && *v > 0.0) {
                candidates.push((p[0] + p[1] + p[2], i));
            }
        }
    }
    if candidates.is_empty() {
        return None;
    }
    let keep = ((candidates.len() as f32 * opts.brightest_fraction).ceil() as usize).clamp(1, candidates.len());
    let split = candidates.len() - keep;
    candidates.select_nth_unstable_by(split, |a, b| a.0.total_cmp(&b.0));
    let samples: Vec<[f32; 3]> = candidates[split..].iter().map(|&(_, i)| img.data[i]).collect();
    median_rgb(&samples)
}

/// Roll base: per-channel median of the frames' samples (FR-CONV-02).
/// Skipped frames must not be passed in.
pub fn roll_base(samples: &[[f32; 3]]) -> Option<[f32; 3]> {
    median_rgb(samples)
}

/// Mask of pixels inside `rect` = false, outside = true, i.e. the rebate
/// region for a crop.
pub fn outside_rect(width: usize, height: usize, rect: PixelRect) -> Mask {
    let mut m = Mask::new_filled(width, height, true);
    let r = rect.clamp_to(width, height);
    for y in r.y..r.y + r.h {
        m.data[y * width + r.x..y * width + r.x + r.w].iter_mut().for_each(|v| *v = false);
    }
    m
}

/// Square dilation by `r` pixels.
#[allow(clippy::needless_range_loop)]
pub fn dilate(mask: &Mask, r: usize) -> Mask {
    if r == 0 || mask.count() == 0 {
        return mask.clone();
    }
    let (w, h) = (mask.width, mask.height);
    // Horizontal then vertical pass.
    let mut tmp = Mask::none(w, h);
    for y in 0..h {
        let row = &mask.data[y * w..(y + 1) * w];
        let mut last: Option<usize> = None;
        // Distance to the nearest set pixel on the left and on the right.
        let mut left = vec![usize::MAX; w];
        for x in 0..w {
            if row[x] {
                last = Some(x);
            }
            if let Some(l) = last {
                left[x] = x - l;
            }
        }
        last = None;
        for x in (0..w).rev() {
            if row[x] {
                last = Some(x);
            }
            let right = last.map(|l| l - x).unwrap_or(usize::MAX);
            tmp.data[y * w + x] = left[x].min(right) <= r;
        }
    }
    let mut out = Mask::none(w, h);
    for x in 0..w {
        let mut last: Option<usize> = None;
        let mut up = vec![usize::MAX; h];
        for y in 0..h {
            if tmp.data[y * w + x] {
                last = Some(y);
            }
            if let Some(l) = last {
                up[y] = y - l;
            }
        }
        last = None;
        for y in (0..h).rev() {
            if tmp.data[y * w + x] {
                last = Some(y);
            }
            let down = last.map(|l| l - y).unwrap_or(usize::MAX);
            out.data[y * w + x] = up[y].min(down) <= r;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: [f32; 3] = [0.84, 0.46, 0.27];

    /// A frame with a clear rebate strip on top, clipped sprocket holes in the
    /// rebate, and denser image below.
    fn frame() -> (RgbImage, Mask) {
        let (w, h) = (300, 200);
        let mut img = RgbImage::new_filled(w, h, [BASE[0] * 0.3, BASE[1] * 0.2, BASE[2] * 0.25]);
        let mut clipped = Mask::none(w, h);
        for y in 0..20 {
            for x in 0..w {
                *img.get_mut(x, y) = BASE;
            }
        }
        for hole in 0..6 {
            for y in 4..14 {
                for x in (20 + hole * 45)..(34 + hole * 45) {
                    *img.get_mut(x, y) = [1.0, 1.0, 1.0];
                    *clipped.get_mut(x, y) = true;
                }
            }
        }
        // Soft hole edges: bright but not flagged as clipped.
        for hole in 0..6 {
            let x = 19 + hole * 45;
            for y in 4..14 {
                *img.get_mut(x, y) = [0.97, 0.9, 0.8];
            }
        }
        (img, clipped)
    }

    #[test]
    fn eyedropper_region_median() {
        let (img, clipped) = frame();
        let s = sample_region(&img, Some(&clipped), PixelRect::new(0, 0, 300, 20)).unwrap();
        for c in 0..3 {
            assert!((s[c] - BASE[c]).abs() < 1e-6);
        }
    }

    #[test]
    fn auto_ignores_clipped_holes_and_their_edges() {
        let (img, clipped) = frame();
        let s = estimate_auto(&img, &clipped, None, AutoBaseOptions::default()).unwrap();
        for c in 0..3 {
            assert!((s[c] - BASE[c]).abs() < 1e-6, "{s:?}");
        }
    }

    #[test]
    fn auto_restricted_to_rebate() {
        let (img, clipped) = frame();
        let rebate = outside_rect(300, 200, PixelRect::new(0, 20, 300, 180));
        let s = estimate_auto(&img, &clipped, Some(&rebate), AutoBaseOptions { brightest_fraction: 0.5, clip_margin: 2 }).unwrap();
        for c in 0..3 {
            assert!((s[c] - BASE[c]).abs() < 1e-6, "{s:?}");
        }
    }

    #[test]
    fn roll_base_is_per_channel_median() {
        let samples = [[0.80, 0.46, 0.27], [0.84, 0.44, 0.29], [0.86, 0.47, 0.25], [0.2, 0.9, 0.9]];
        let b = roll_base(&samples).unwrap();
        assert!((b[0] - 0.82).abs() < 1e-6 && (b[1] - 0.465).abs() < 1e-6 && (b[2] - 0.28).abs() < 1e-6, "{b:?}");
    }

    #[test]
    fn dilation() {
        let mut m = Mask::none(7, 7);
        *m.get_mut(3, 3) = true;
        let d = dilate(&m, 1);
        assert_eq!(d.count(), 9);
        assert!(d.get(2, 2) & d.get(4, 4) & !d.get(1, 3));
    }
}
