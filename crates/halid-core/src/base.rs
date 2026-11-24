//! Film base sampling (FR-CONV-02/03). The base is sampled on the stage-2
//! (flat-fielded) image in **uncropped** coordinates, because the rebate lies
//! outside the crop (§8, stage 3 note). Each frame's automatic sample comes
//! with its detection ([`crate::detect`]), from its rebate; here are the
//! eyedropper, the roll's base and each frame's scan exposure.
//!
//! A scanning camera left to choose its exposure (aperture priority,
//! program) lets more or less light through to each frame, and the base it
//! sees moves with it. So each frame's base is the roll's at that frame's
//! scan exposure, from its EXIF rather than its own rebate: on two real
//! rolls scanned that way, the EXIF follows the rebate to within about
//! 0.03 density (the camera's settings are nominal), where a rebate sample
//! alone was off by 0.28 on a frame detection was sure of. A roll scanned
//! at one exposure has none of it, to the bit.
//!
//! Note on sensitivity: with auto levels, a per-channel error in the base is
//! a constant density offset that `Lo`/`Hi` absorb exactly, so `N` does not
//! depend on the base at all (see the `levels_absorb_base_error` test in
//! `pipeline`). The base matters for manual level overrides, the ε floor,
//! the B&W collapse, and for showing meaningful densities.

use crate::image::{median_rgb, Mask, PixelRect, RgbImage};
use crate::model::Exposure;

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

/// Roll base: per-channel median of the frames' samples (FR-CONV-02),
/// each brought to the roll's exposure first ([`at_stops`]). Skipped frames
/// must not be passed in.
pub fn roll_base(samples: &[[f32; 3]]) -> Option<[f32; 3]> {
    median_rgb(samples)
}

/// Each frame's scan exposure, in stops from the roll's (FR-CONV-02): its
/// exposure time, f-number and ISO speed, each from the frames' median,
/// summed. A setting a frame doesn't record (a manual lens's f-number), or
/// a frame with no exposure at all, counts as the roll's. A roll scanned at
/// one exposure is 0 for every frame, exactly.
pub fn exposure_stops(exposures: &[Option<Exposure>]) -> Vec<f32> {
    let stops: Vec<[Option<f32>; 3]> = exposures
        .iter()
        .map(|e| e.map_or([None; 3], |e| e.stops()))
        .collect();
    let roll: [Option<f32>; 3] = std::array::from_fn(|i| {
        let mut v: Vec<f32> = stops.iter().filter_map(|s| s[i]).collect();
        v.sort_by(f32::total_cmp);
        // The middle one, or the upper of the middle two: a frame's own.
        v.get(v.len() / 2).copied()
    });
    stops
        .iter()
        .map(|s| {
            s.iter()
                .zip(&roll)
                .filter_map(|(s, roll)| Some(s.as_ref()? - roll.as_ref()?))
                .sum()
        })
        .collect()
}

/// A base at `stops` more scan exposure: brighter by 2^stops. At 0 it is
/// `base` as it was, to the bit.
pub fn at_stops(base: [f32; 3], stops: f32) -> [f32; 3] {
    if stops == 0.0 {
        return base;
    }
    let gain = stops.exp2();
    base.map(|c| c * gain)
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

    fn exposure(time: f32, aperture: Option<f32>, iso: Option<u32>) -> Option<Exposure> {
        Some(Exposure {
            time,
            aperture,
            iso,
        })
    }

    #[test]
    fn a_roll_at_one_exposure_has_no_stops_and_keeps_its_base_to_the_bit() {
        let one = exposure(1.0 / 320.0, Some(5.6), Some(200));
        let stops = exposure_stops(&[one, one, one, None]);
        assert_eq!(stops, [0.0; 4]);
        let b = [0.8413, 0.4627, 0.2719];
        assert_eq!(at_stops(b, 0.0), b);
        assert_eq!(exposure_stops(&[]), Vec::<f32>::new());
    }

    #[test]
    fn each_frame_is_in_stops_from_the_rolls_median_setting_by_setting() {
        let stops = exposure_stops(&[
            exposure(1.0 / 250.0, Some(5.6), Some(200)),
            // A stop shorter, a stop narrower.
            exposure(1.0 / 500.0, Some(8.0), Some(200)),
            // ISO 400: a stop brighter.
            exposure(1.0 / 250.0, Some(5.6), Some(400)),
            // No f-number recorded: only its time counts, a stop longer.
            exposure(1.0 / 125.0, None, Some(200)),
            // No exposure at all: the roll's.
            None,
        ]);
        // f/5.6 is nominal: 2^2.5 is 5.66.
        let want = [0.0, -2.0, 1.0, 1.0, 0.0];
        for (s, w) in stops.iter().zip(want) {
            assert!((s - w).abs() < 0.05, "{stops:?}");
        }
    }

    #[test]
    fn a_base_follows_its_frames_exposure() {
        let b = [0.8, 0.4, 0.2];
        let brighter = at_stops(b, 1.0);
        let darker = at_stops(b, -0.5);
        for c in 0..3 {
            assert!((brighter[c] - 2.0 * b[c]).abs() < 1e-6);
            assert!((darker[c] - b[c] / 2f32.sqrt()).abs() < 1e-6);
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
