//! Output ICC profiles built with Little CMS (FR-EXP-02, §8 stage 10).
//!
//! Each RGB profile is a matrix/shaper profile made from the same
//! primaries, white point and transfer function that `fc-core` encodes
//! with, so the embedded profile describes the pixels exactly (see the
//! `fc_core_matches_lcms` test). A greyscale export (a B&W frame) embeds a
//! grey profile on the same space's white point and tone curve.

use fc_core::color::{Primaries, Xy};
use fc_core::{Channels, OutputSpace};
use lcms2::{CIExyY, CIExyYTRIPLE, Locale, Profile, Tag, TagSignature, ToneCurve, MLU};

#[derive(Debug, thiserror::Error)]
pub enum IccError {
    #[error("Little CMS error: {0}")]
    Lcms(#[from] lcms2::Error),
}

fn xyy(p: Xy) -> CIExyY {
    CIExyY { x: p.0, y: p.1, Y: 1.0 }
}

/// Parametric transfer curve (encoded → linear) matching
/// [`OutputSpace::decode`].
fn trc(space: OutputSpace) -> Result<ToneCurve, IccError> {
    Ok(match space {
        // Type 4: Y = (aX + b)^γ for X ≥ d, else cX.
        OutputSpace::Srgb => ToneCurve::new_parametric(4, &[2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045])?,
        OutputSpace::AdobeRgb => ToneCurve::new(563.0 / 256.0),
        OutputSpace::ProPhoto => ToneCurve::new_parametric(4, &[1.8, 1.0, 0.0, 1.0 / 16.0, 16.0 / 512.0])?,
    })
}

fn build(primaries: &Primaries, channels: Channels, curve: &ToneCurve, description: &str) -> Result<Profile, IccError> {
    let mut profile = match channels {
        Channels::Rgb => {
            let triple = CIExyYTRIPLE { Red: xyy(primaries.r), Green: xyy(primaries.g), Blue: xyy(primaries.b) };
            Profile::new_rgb(&xyy(primaries.white), &triple, &[curve, curve, curve])?
        }
        Channels::Grey => Profile::new_gray(&xyy(primaries.white), curve)?,
    };
    let mut desc = MLU::new(1);
    desc.set_text(description, Locale::none());
    profile.write_tag(TagSignature::ProfileDescriptionTag, Tag::MLU(&desc));
    let mut copyright = MLU::new(1);
    copyright.set_text("No copyright, use freely", Locale::none());
    profile.write_tag(TagSignature::CopyrightTag, Tag::MLU(&copyright));
    // ICC v2 for the widest compatibility with viewers and print services;
    // Little CMS converts the tags (parametric curves become tables).
    profile.set_version(ICC_VERSION);
    Ok(profile)
}

/// Version of the embedded profiles.
///
/// SPEC: FR-EXP-02 does not say which ICC version to embed. We write v2.4,
/// which every colour-managed application reads; v4 is still unsupported in
/// some older viewers.
pub const ICC_VERSION: f64 = 2.4;

/// Profile description embedded for each export space, in RGB or grey.
pub fn description(space: OutputSpace, channels: Channels) -> &'static str {
    match (channels, space) {
        (Channels::Rgb, OutputSpace::Srgb) => "sRGB (film-converter)",
        (Channels::Rgb, OutputSpace::AdobeRgb) => "Adobe RGB (1998)-compatible (film-converter)",
        (Channels::Rgb, OutputSpace::ProPhoto) => "ProPhoto RGB (film-converter)",
        (Channels::Grey, OutputSpace::Srgb) => "Grey, sRGB tone curve (film-converter)",
        (Channels::Grey, OutputSpace::AdobeRgb) => "Grey, Adobe RGB (1998)-compatible tone curve (film-converter)",
        (Channels::Grey, OutputSpace::ProPhoto) => "Grey, ProPhoto RGB tone curve (film-converter)",
    }
}

/// The lcms2 profile for an export space, in RGB or grey.
pub fn profile(space: OutputSpace, channels: Channels) -> Result<Profile, IccError> {
    build(space.primaries(), channels, &trc(space)?, description(space, channels))
}

/// Creation date written into every profile header (ICC.1 §7.2.1):
/// 2026-09-29 00:00:00. Little CMS stamps the current time otherwise, which
/// would make identical exports differ byte for byte.
const HEADER_DATE: [u16; 6] = [2026, 9, 29, 0, 0, 0];

/// Serialised ICC profile to embed in TIFF/JPEG output. Deterministic.
pub fn icc_bytes(space: OutputSpace, channels: Channels) -> Result<Vec<u8>, IccError> {
    let mut bytes = profile(space, channels)?.icc()?;
    for (i, v) in HEADER_DATE.iter().enumerate() {
        bytes[24 + 2 * i..26 + 2 * i].copy_from_slice(&v.to_be_bytes());
    }
    // The profile ID (bytes 84..100) is an MD5 that would cover the date; it
    // is reserved in v2 and optional in v4, so leave it unset.
    bytes[84..100].fill(0);
    Ok(bytes)
}

/// Linear Rec.2020 (the working space), for cross-checks.
pub fn linear_rec2020() -> Result<Profile, IccError> {
    build(&fc_core::color::REC2020, Channels::Rgb, &ToneCurve::new(1.0), "Linear Rec.2020 (film-converter working space)")
}

/// Linear grey on a space's white point, for cross-checks.
pub fn linear_grey(space: OutputSpace) -> Result<Profile, IccError> {
    build(space.primaries(), Channels::Grey, &ToneCurve::new(1.0), "Linear grey (film-converter)")
}

#[cfg(test)]
mod tests {
    use super::*;
    use fc_core::color::mat_vec;
    use lcms2::{Intent, PixelFormat, Transform};

    const SPACES: [OutputSpace; 3] = [OutputSpace::Srgb, OutputSpace::AdobeRgb, OutputSpace::ProPhoto];

    #[test]
    fn profiles_are_valid_and_described() {
        for space in SPACES {
            for channels in [Channels::Rgb, Channels::Grey] {
                let bytes = icc_bytes(space, channels).unwrap();
                assert!(bytes.len() > 200);
                assert_eq!(&bytes[36..40], b"acsp", "ICC signature");
                assert_eq!(bytes, icc_bytes(space, channels).unwrap(), "deterministic");
                assert_eq!(&bytes[24..28], &[0x07, 0xEA, 0x00, 0x09]);
                let colour_space = match channels {
                    Channels::Rgb => b"RGB ",
                    Channels::Grey => b"GRAY",
                };
                assert_eq!(&bytes[16..20], colour_space, "{space:?} {channels:?}");
                let parsed = Profile::new_icc(&bytes).unwrap();
                // Little CMS counts a grey tone curve as a shaper too.
                assert!(parsed.is_matrix_shaper());
                assert!((parsed.version() - ICC_VERSION).abs() < 0.05, "version {}", parsed.version());
                let desc = parsed.info(lcms2::InfoType::Description, Locale::none()).unwrap();
                assert_eq!(desc, description(space, channels));
            }
        }
    }

    /// Stage 10 in `fc-core` (matrix + OETF) must agree with a Little CMS
    /// transform from linear Rec.2020 into the embedded profile.
    #[test]
    fn fc_core_matches_lcms() {
        let src = linear_rec2020().unwrap();
        for space in SPACES {
            let dst = Profile::new_icc(&icc_bytes(space, Channels::Rgb).unwrap()).unwrap();
            let xf: Transform<[f32; 3], [f32; 3]> =
                Transform::new(&src, PixelFormat::RGB_FLT, &dst, PixelFormat::RGB_FLT, Intent::RelativeColorimetric).unwrap();
            let to_export = space.from_rec2020();
            let mut rng = fc_core::synth::SplitMix64(42);
            let mut worst = 0f32;
            let mut n = 0;
            while n < 2000 {
                let lin = [rng.next_f32(), rng.next_f32(), rng.next_f32()];
                let e = mat_vec(&to_export, lin.map(|v| v as f64));
                if e.iter().any(|v| !(0.0..=1.0).contains(v)) {
                    continue; // out of the export gamut; clipping differs by design
                }
                n += 1;
                let ours = e.map(|v| space.encode(v as f32));
                let mut theirs = [[0f32; 3]];
                xf.transform_pixels(&[lin], &mut theirs);
                for c in 0..3 {
                    worst = worst.max((ours[c] - theirs[0][c]).abs());
                }
            }
            // Measured: ≤ 4.9e-4 (s15.16 colorants, v2 tabulated curves),
            // i.e. about 0.1 of an 8-bit level.
            assert!(worst < 1e-3, "{space:?}: max encoded difference {worst}");
        }
    }

    /// A B&W export's grey values, encoded by `fc-core`, agree with Little
    /// CMS's transform from linear grey into the embedded grey profile.
    #[test]
    fn fc_core_matches_lcms_in_grey() {
        for space in SPACES {
            let src = linear_grey(space).unwrap();
            let dst = Profile::new_icc(&icc_bytes(space, Channels::Grey).unwrap()).unwrap();
            let xf: Transform<f32, f32> = Transform::new(&src, PixelFormat::GRAY_FLT, &dst, PixelFormat::GRAY_FLT, Intent::RelativeColorimetric).unwrap();
            let lin: Vec<f32> = (0..=1000).map(|i| i as f32 / 1000.0).collect();
            let mut theirs = vec![0f32; lin.len()];
            xf.transform_pixels(&lin, &mut theirs);
            let worst = lin.iter().zip(&theirs).map(|(&v, &t)| (space.encode(v) - t).abs()).fold(0f32, f32::max);
            assert!(worst < 1e-3, "{space:?}: max encoded difference {worst}");
        }
    }
}
