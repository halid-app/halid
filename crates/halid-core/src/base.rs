//! Film base sampling (FR-CONV-02/03). The base is sampled on the stage-2
//! (flat-fielded) image in **uncropped** coordinates, because the rebate lies
//! outside the crop (§8, stage 3 note). Each frame's automatic sample comes
//! with its detection ([`crate::detect`]), from its rebate; here are the
//! eyedropper and the roll's base.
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

/// Roll base: per-channel median of the frames' samples (FR-CONV-02).
/// Skipped frames must not be passed in.
pub fn roll_base(samples: &[[f32; 3]]) -> Option<[f32; 3]> {
    median_rgb(samples)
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
    fn roll_base_is_per_channel_median() {
        let samples = [
            [0.80, 0.46, 0.27],
            [0.84, 0.44, 0.29],
            [0.86, 0.47, 0.25],
            [0.2, 0.9, 0.9],
        ];
        let b = roll_base(&samples).unwrap();
        assert!(
            (b[0] - 0.82).abs() < 1e-6 && (b[1] - 0.465).abs() < 1e-6 && (b[2] - 0.28).abs() < 1e-6,
            "{b:?}"
        );
    }
}
