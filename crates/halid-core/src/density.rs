//! Stages 4 and 5: base normalisation and negative density.
//!
//! ```text
//! T_c = I''_c / B_c
//! D_c = −log10(max(T_c, ε))
//! ```

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::image::{GrayImage, RgbImage};

/// Floor for transmittance before the log. SPEC: §8 does not give ε; 1e-6
/// caps density at 6.0, well past any real negative.
pub const EPSILON_T: f32 = 1e-6;

/// Stage-5 output: RGB density for C-41, one channel for B&W.
#[derive(Clone, Debug, PartialEq)]
pub enum DensityImage {
    Rgb(RgbImage),
    Gray(GrayImage),
}

impl DensityImage {
    pub fn dims(&self) -> (usize, usize) {
        match self {
            DensityImage::Rgb(i) => (i.width, i.height),
            DensityImage::Gray(i) => (i.width, i.height),
        }
    }

    pub fn channels(&self) -> usize {
        self.layout().count()
    }

    /// The channels it renders to: an export of a B&W frame is greyscale.
    pub fn layout(&self) -> crate::image::Channels {
        match self {
            DensityImage::Rgb(_) => crate::image::Channels::Rgb,
            DensityImage::Gray(_) => crate::image::Channels::Grey,
        }
    }

    /// Pixel `i`'s densities, one per channel.
    pub fn samples(&self, i: usize) -> &[f32] {
        match self {
            DensityImage::Rgb(img) => &img.data[i][..],
            DensityImage::Gray(img) => std::slice::from_ref(&img.data[i]),
        }
    }
}

/// B&W source channel (FR-CONV-05).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum BwSource {
    #[default]
    Luminance,
    R,
    G,
    B,
}

/// Stage 5 for one transmittance. A NaN (0 · ∞, say) reads as ε, as 0
/// does: `max` takes the number over a NaN.
#[inline]
pub fn transmittance_to_density(t: f32) -> f32 {
    -(t.max(EPSILON_T)).log10()
}

/// Stages 4–5 for colour: in place, `I''` becomes `D`.
pub fn rgb_to_density(mut img: RgbImage, base: [f32; 3]) -> RgbImage {
    let inv = base.map(|b| 1.0 / b.max(EPSILON_T));
    img.data.par_iter_mut().for_each(|p| {
        for c in 0..3 {
            p[c] = transmittance_to_density(p[c] * inv[c]);
        }
    });
    img
}

/// Stages 4–5 for B&W: base-normalise each channel, collapse to one
/// transmittance, then take density.
///
/// SPEC: §8 says stages 1–5 run on RGB "then collapse to one channel" without
/// saying whether the collapse is done on transmittance or on density. We
/// collapse in transmittance (linear light), which is what "luminance"
/// means; `luma` are the camera-RGB luminance weights (see
/// [`crate::color::camera_luma_weights`]).
pub fn rgb_to_density_bw(
    img: &RgbImage,
    base: [f32; 3],
    source: BwSource,
    luma: [f32; 3],
) -> GrayImage {
    let inv = base.map(|b| 1.0 / b.max(EPSILON_T));
    let w = match source {
        BwSource::Luminance => luma,
        BwSource::R => [1.0, 0.0, 0.0],
        BwSource::G => [0.0, 1.0, 0.0],
        BwSource::B => [0.0, 0.0, 1.0],
    };
    let data = img
        .data
        .par_iter()
        .map(|p| {
            transmittance_to_density(
                w[0] * p[0] * inv[0] + w[1] * p[1] * inv[1] + w[2] * p[2] * inv[2],
            )
        })
        .collect();
    GrayImage::from_vec(img.width, img.height, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn density_of_known_transmittance() {
        assert!((transmittance_to_density(1.0)).abs() < 1e-7);
        assert!((transmittance_to_density(0.1) - 1.0).abs() < 1e-6);
        assert!((transmittance_to_density(0.01) - 2.0).abs() < 1e-6);
        assert_eq!(transmittance_to_density(0.0), 6.0);
        assert_eq!(transmittance_to_density(-1.0), 6.0);
        assert_eq!(
            transmittance_to_density(f32::NAN),
            6.0,
            "an unreadable pixel reads as ε"
        );
        // Brighter than base (e.g. sprocket hole) is negative density.
        assert!(transmittance_to_density(2.0) < 0.0);
    }

    #[test]
    fn base_normalisation_removes_orange_mask() {
        let base = [0.84, 0.46, 0.27];
        // Film base itself → D = 0 in every channel.
        let img = RgbImage::from_vec(
            2,
            1,
            vec![base, [base[0] * 0.1, base[1] * 0.01, base[2] * 0.5]],
        );
        let d = rgb_to_density(img, base);
        for v in d.data[0] {
            assert!(v.abs() < 1e-6);
        }
        assert!((d.data[1][0] - 1.0).abs() < 1e-5);
        assert!((d.data[1][1] - 2.0).abs() < 1e-5);
        assert!((d.data[1][2] - std::f32::consts::LOG10_2).abs() < 1e-5);
    }

    #[test]
    fn bw_collapse_in_transmittance() {
        let base = [0.9, 0.8, 0.7];
        let img = RgbImage::from_vec(1, 1, vec![[0.09, 0.08, 0.07]]);
        let luma = [0.25, 0.5, 0.25];
        let d = rgb_to_density_bw(&img, base, BwSource::Luminance, luma);
        // Every channel has T = 0.1, so D = 1 whatever the weights.
        assert!((d.data[0] - 1.0).abs() < 1e-5);
        let img = RgbImage::from_vec(1, 1, vec![[0.9, 0.08, 0.07]]);
        let r = rgb_to_density_bw(&img, base, BwSource::R, luma);
        assert!(r.data[0].abs() < 1e-6);
    }
}
