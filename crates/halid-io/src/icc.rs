//! Output ICC profiles (FR-EXP-02): matrix/shaper, from the primaries and curves we encode with.

use halid_core::color::{Primaries, Xy};
use halid_core::{Channels, OutputSpace};
use lcms2::{CIExyY, CIExyYTRIPLE, Locale, Profile, Tag, TagSignature, ToneCurve, MLU};

#[derive(Debug, thiserror::Error)]
pub enum IccError {
    #[error("Little CMS error: {0}")]
    Lcms(#[from] lcms2::Error),
}

fn xyy(p: Xy) -> CIExyY {
    CIExyY {
        x: p.0,
        y: p.1,
        Y: 1.0,
    }
}

/// Encoded → linear, matching [`OutputSpace::decode`].
fn trc(space: OutputSpace) -> Result<ToneCurve, IccError> {
    Ok(match space {
        // Type 4: Y = (aX + b)^γ for X ≥ d, else cX.
        OutputSpace::Srgb => {
            ToneCurve::new_parametric(4, &[2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045])?
        }
        OutputSpace::AdobeRgb => ToneCurve::new(563.0 / 256.0),
        OutputSpace::ProPhoto => {
            ToneCurve::new_parametric(4, &[1.8, 1.0, 0.0, 1.0 / 16.0, 16.0 / 512.0])?
        }
    })
}

fn build(
    primaries: &Primaries,
    channels: Channels,
    curve: &ToneCurve,
    description: &str,
) -> Result<Profile, IccError> {
    let mut profile = match channels {
        Channels::Rgb => {
            let triple = CIExyYTRIPLE {
                Red: xyy(primaries.r),
                Green: xyy(primaries.g),
                Blue: xyy(primaries.b),
            };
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
    // Little CMS converts the tags (parametric curves become tables).
    profile.set_version(ICC_VERSION);
    Ok(profile)
}

/// SPEC: FR-EXP-02 names no version; v2.4 is read everywhere, v4 not by some older viewers.
pub const ICC_VERSION: f64 = 2.4;

pub fn description(space: OutputSpace, channels: Channels) -> String {
    match channels {
        Channels::Rgb => format!("{} (Halid)", space.label()),
        Channels::Grey => format!("Grey, {} tone curve (Halid)", space.label()),
    }
}

pub fn profile(space: OutputSpace, channels: Channels) -> Result<Profile, IccError> {
    build(
        space.primaries(),
        channels,
        &trc(space)?,
        &description(space, channels),
    )
}

/// Fixed: Little CMS stamps the current time otherwise, and identical exports would differ.
const HEADER_DATE: [u16; 6] = [2026, 9, 29, 0, 0, 0];

/// Deterministic, byte for byte.
pub fn icc_bytes(space: OutputSpace, channels: Channels) -> Result<Vec<u8>, IccError> {
    let mut bytes = profile(space, channels)?.icc()?;
    for (i, v) in HEADER_DATE.iter().enumerate() {
        bytes[24 + 2 * i..26 + 2 * i].copy_from_slice(&v.to_be_bytes());
    }
    // The profile ID, an MD5 over the date too: reserved in v2, optional in v4.
    bytes[84..100].fill(0);
    Ok(bytes)
}

/// The working space, for cross-checks.
pub fn linear_rec2020() -> Result<Profile, IccError> {
    build(
        &halid_core::color::REC2020,
        Channels::Rgb,
        &ToneCurve::new(1.0),
        "Linear Rec.2020 (Halid working space)",
    )
}

/// For cross-checks.
pub fn linear_grey(space: OutputSpace) -> Result<Profile, IccError> {
    build(
        space.primaries(),
        Channels::Grey,
        &ToneCurve::new(1.0),
        "Linear grey (Halid)",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use halid_core::color::mat_vec;
    use lcms2::{Intent, PixelFormat, Transform};

    #[test]
    fn profiles_are_valid_and_described() {
        for space in OutputSpace::ALL {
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
                assert!(
                    (parsed.version() - ICC_VERSION).abs() < 0.05,
                    "version {}",
                    parsed.version()
                );
                let desc = parsed
                    .info(lcms2::InfoType::Description, Locale::none())
                    .unwrap();
                assert_eq!(desc, description(space, channels));
            }
        }
    }

    /// Stage 10 (matrix + OETF) agrees with Little CMS into the embedded profile.
    #[test]
    fn halid_core_matches_lcms() {
        let src = linear_rec2020().unwrap();
        for space in OutputSpace::ALL {
            let dst = Profile::new_icc(&icc_bytes(space, Channels::Rgb).unwrap()).unwrap();
            let xf: Transform<[f32; 3], [f32; 3]> = Transform::new(
                &src,
                PixelFormat::RGB_FLT,
                &dst,
                PixelFormat::RGB_FLT,
                Intent::RelativeColorimetric,
            )
            .unwrap();
            let to_export = space.from_rec2020();
            let mut rng = halid_core::synth::SplitMix64(42);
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
            // Measured ≤ 4.9e-4 (s15.16 colorants, v2 curves): about 0.1 of an 8-bit level.
            assert!(worst < 1e-3, "{space:?}: max encoded difference {worst}");
        }
    }

    /// The same in grey, for a B&W export.
    #[test]
    fn halid_core_matches_lcms_in_grey() {
        for space in OutputSpace::ALL {
            let src = linear_grey(space).unwrap();
            let dst = Profile::new_icc(&icc_bytes(space, Channels::Grey).unwrap()).unwrap();
            let xf: Transform<f32, f32> = Transform::new(
                &src,
                PixelFormat::GRAY_FLT,
                &dst,
                PixelFormat::GRAY_FLT,
                Intent::RelativeColorimetric,
            )
            .unwrap();
            let lin: Vec<f32> = (0..=1000).map(|i| i as f32 / 1000.0).collect();
            let mut theirs = vec![0f32; lin.len()];
            xf.transform_pixels(&lin, &mut theirs);
            let worst = lin
                .iter()
                .zip(&theirs)
                .map(|(&v, &t)| (space.encode(v) - t).abs())
                .fold(0f32, f32::max);
            assert!(worst < 1e-3, "{space:?}: max encoded difference {worst}");
        }
    }
}
