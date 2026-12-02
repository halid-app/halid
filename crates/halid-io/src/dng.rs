//! A minimal DNG writer for synthetic test fixtures, with a camera's preview; not an export format.

use std::io::{self, Seek, Write};
use std::path::Path;

use halid_core::color::OutputSpace;
use halid_core::model::Exposure;
use halid_core::{LinearFrame, RgbImage};
use tiff::encoder::{Rational, SRational, TiffEncoder};
use tiff::tags::{CompressionMethod, PhotometricInterpretation, PlanarConfiguration, Tag};
use tiff::TiffResult;

use crate::atomic::{write_atomic, Overwrite};
use crate::image_io::Ifd;
use crate::metadata::{self, tag};

#[derive(Clone, Debug)]
pub struct CfaDng<'a> {
    pub width: u32,
    pub height: u32,
    /// 0 = R, 1 = G, 2 = B, row-major, from the active area's top-left, as in DNG.
    pub pattern: &'a [u8],
    pub pattern_dim: (u16, u16),
    pub data: &'a [u16],
    /// Repeats over `black_repeat` (rows, cols) from the active area's top-left.
    pub black_levels: &'a [u16],
    pub black_repeat: (u16, u16),
    pub white_level: u16,
    /// (top, left, bottom, right); `None` = the whole image.
    pub active_area: Option<[u32; 4]>,
    pub make: &'a str,
    pub model: &'a str,
    /// XYZ→camera, D65 (`ColorMatrix1`).
    pub color_matrix: [[f64; 3]; 3],
    /// "YYYY:MM:DD HH:MM:SS", in IFD 0 as TIFF/EP puts it.
    pub captured: Option<&'a str>,
    pub exposure: Option<Exposure>,
    /// In a SubIFD with `NewSubFileType` 1, where DNG readers look.
    pub preview: Option<Preview<'a>>,
}

/// 8-bit RGB, row-major.
#[derive(Clone, Copy, Debug)]
pub struct Preview<'a> {
    pub width: u32,
    pub height: u32,
    pub rgb: &'a [u8],
}

pub const BAYER_RGGB: [u8; 4] = [0, 1, 1, 2];
/// The common X-Trans layout.
pub const XTRANS: [u8; 36] = [
    1, 1, 0, 1, 1, 2, //
    1, 1, 2, 1, 1, 0, //
    2, 0, 1, 0, 2, 1, //
    1, 1, 2, 1, 1, 0, //
    1, 1, 0, 1, 1, 2, //
    0, 2, 1, 2, 0, 1,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cfa {
    Bayer,
    XTrans,
}

impl Cfa {
    /// Row-major, and its size (rows, cols).
    pub fn pattern(self) -> (&'static [u8], (u16, u16)) {
        match self {
            Cfa::Bayer => (&BAYER_RGGB, (2, 2)),
            Cfa::XTrans => (&XTRANS, (6, 6)),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Synthetic<'a> {
    pub cfa: Cfa,
    pub make: &'a str,
    pub model: &'a str,
    pub captured: Option<&'a str>,
    pub exposure: Option<Exposure>,
}

/// The levels [`write_linear`] writes: a 14-bit RAW.
const BLACK: u16 = 512;
const WHITE: u16 = 16383;

/// A camera's smallest.
const PREVIEW_LONG_EDGE: usize = 256;

/// TIFF/EP's and DNG's, which `tiff` doesn't name.
mod tags {
    pub const CFA_REPEAT_PATTERN_DIM: u16 = 33421;
    pub const CFA_PATTERN: u16 = 33422;
    pub const DNG_VERSION: u16 = 50706;
    pub const DNG_BACKWARD_VERSION: u16 = 50707;
    pub const UNIQUE_CAMERA_MODEL: u16 = 50708;
    pub const CFA_PLANE_COLOR: u16 = 50710;
    pub const CFA_LAYOUT: u16 = 50711;
    pub const BLACK_LEVEL_REPEAT_DIM: u16 = 50713;
    pub const BLACK_LEVEL: u16 = 50714;
    pub const WHITE_LEVEL: u16 = 50717;
    pub const COLOR_MATRIX_1: u16 = 50721;
    pub const AS_SHOT_NEUTRAL: u16 = 50728;
    pub const CALIBRATION_ILLUMINANT_1: u16 = 50778;
    pub const ACTIVE_AREA: u16 = 50829;
}

/// TIFF/EP's photometric interpretation for a colour filter array.
const CFA: u16 = 32803;
/// DNG's light source for D65.
const D65: u16 = 21;

pub fn encode(d: &CfaDng) -> Vec<u8> {
    assert_eq!(d.data.len(), d.width as usize * d.height as usize);
    assert_eq!(
        d.pattern.len(),
        d.pattern_dim.0 as usize * d.pattern_dim.1 as usize
    );
    assert_eq!(
        d.black_levels.len(),
        d.black_repeat.0 as usize * d.black_repeat.1 as usize
    );
    let mut out = io::Cursor::new(Vec::new());
    write_dng(&mut out, d).expect("a DNG written to memory");
    out.into_inner()
}

/// The preview's IFD first, as IFD 0 points to it.
fn write_dng<W: Write + Seek>(w: W, d: &CfaDng) -> TiffResult<()> {
    let mut enc = TiffEncoder::new(w)?;
    let preview = d.preview.map(|p| write_preview(&mut enc, p)).transpose()?;
    let mut dir = Ifd::image(&mut enc)?;
    let raw_at = dir.write_data(d.data)?;
    dir.write_tag(Tag::NewSubfileType, 0u32)?;
    dir.write_tag(Tag::ImageWidth, d.width)?;
    dir.write_tag(Tag::ImageLength, d.height)?;
    dir.write_tag(Tag::BitsPerSample, 16u16)?;
    dir.write_tag(Tag::Compression, CompressionMethod::None.to_u16())?;
    dir.write_tag(Tag::PhotometricInterpretation, CFA)?;
    dir.write_tag(Tag::Make, d.make)?;
    dir.write_tag(Tag::Model, d.model)?;
    dir.write_tag(Tag::StripOffsets, raw_at)?;
    dir.write_tag(Tag::Orientation, 1u16)?;
    dir.write_tag(Tag::SamplesPerPixel, 1u16)?;
    dir.write_tag(Tag::RowsPerStrip, d.height)?;
    dir.write_tag(Tag::StripByteCounts, d.data.len() as u32 * 2)?;
    dir.write_tag(
        Tag::PlanarConfiguration,
        PlanarConfiguration::Chunky.to_u16(),
    )?;
    dir.write_tag(Tag::Software, "Halid synthetic fixture")?;
    dir.write_tag(
        tag(tags::CFA_REPEAT_PATTERN_DIM),
        [d.pattern_dim.0, d.pattern_dim.1],
    )?;
    dir.write_tag(tag(tags::CFA_PATTERN), d.pattern)?;
    dir.write_tag(tag(tags::DNG_VERSION), [1u8, 4, 0, 0])?;
    dir.write_tag(tag(tags::DNG_BACKWARD_VERSION), [1u8, 1, 0, 0])?;
    dir.write_tag(
        tag(tags::UNIQUE_CAMERA_MODEL),
        &*format!("{} {}", d.make, d.model),
    )?;
    dir.write_tag(tag(tags::CFA_PLANE_COLOR), [0u8, 1, 2])?;
    dir.write_tag(tag(tags::CFA_LAYOUT), 1u16)?;
    dir.write_tag(
        tag(tags::BLACK_LEVEL_REPEAT_DIM),
        [d.black_repeat.0, d.black_repeat.1],
    )?;
    dir.write_tag(tag(tags::BLACK_LEVEL), d.black_levels)?;
    dir.write_tag(tag(tags::WHITE_LEVEL), d.white_level)?;
    let cm: [SRational; 9] = std::array::from_fn(|i| SRational {
        n: (d.color_matrix[i / 3][i % 3] * 1_000_000.0).round() as i32,
        d: 1_000_000,
    });
    dir.write_tag(tag(tags::COLOR_MATRIX_1), cm)?;
    let one = || Rational { n: 1, d: 1 };
    dir.write_tag(tag(tags::AS_SHOT_NEUTRAL), [one(), one(), one()])?;
    dir.write_tag(tag(tags::CALIBRATION_ILLUMINANT_1), D65)?;
    if let Some(area) = d.active_area {
        dir.write_tag(tag(tags::ACTIVE_AREA), area)?;
    }
    if let Some(t) = d.captured {
        dir.write_tag(tag(metadata::tags::DATE_TIME_ORIGINAL), t)?;
    }
    if let Some(e) = d.exposure {
        let rational = |v: f32| Rational {
            n: (v as f64 * 1_000_000.0).round() as u32,
            d: 1_000_000,
        };
        dir.write_tag(tag(metadata::tags::EXPOSURE_TIME), rational(e.time))?;
        if let Some(n) = e.aperture {
            dir.write_tag(tag(metadata::tags::F_NUMBER), rational(n))?;
        }
        if let Some(iso) = e.iso {
            dir.write_tag(tag(metadata::tags::ISO), iso.min(u16::MAX as u32) as u16)?;
        }
    }
    if let Some(at) = preview {
        dir.write_tag(Tag::SubIfd, at)?;
    }
    dir.finish()?;
    Ok(())
}

/// 8-bit RGB, `NewSubFileType` 1.
fn write_preview<W: Write + Seek>(enc: &mut TiffEncoder<W>, p: Preview) -> TiffResult<u32> {
    assert_eq!(p.rgb.len(), p.width as usize * p.height as usize * 3);
    let mut dir = Ifd::extra(enc)?;
    let rgb_at = dir.write_data(p.rgb)?;
    dir.write_tag(Tag::NewSubfileType, 1u32)?;
    dir.write_tag(Tag::ImageWidth, p.width)?;
    dir.write_tag(Tag::ImageLength, p.height)?;
    dir.write_tag(Tag::BitsPerSample, [8u16; 3])?;
    dir.write_tag(Tag::Compression, CompressionMethod::None.to_u16())?;
    dir.write_tag(
        Tag::PhotometricInterpretation,
        PhotometricInterpretation::RGB.to_u16(),
    )?;
    dir.write_tag(Tag::StripOffsets, rgb_at)?;
    dir.write_tag(Tag::SamplesPerPixel, 3u16)?;
    dir.write_tag(Tag::RowsPerStrip, p.height)?;
    dir.write_tag(Tag::StripByteCounts, p.rgb.len() as u32)?;
    dir.write_tag(
        Tag::PlanarConfiguration,
        PlanarConfiguration::Chunky.to_u16(),
    )?;
    dir.finish()
}

pub fn write(path: &Path, d: &CfaDng, overwrite: Overwrite) -> io::Result<()> {
    let bytes = encode(d);
    write_atomic(path, overwrite, |w| w.write_all(&bytes))
}

/// As a 14-bit DNG with Rec.2020 primaries, so stage 9's matrix is the identity.
pub fn write_linear(path: &Path, img: &RgbImage, synthetic: &Synthetic) -> io::Result<()> {
    let (pattern, pattern_dim) = synthetic.cfa.pattern();
    let (width, height, rgb) = preview(img);
    let dng = CfaDng {
        width: img.width as u32,
        height: img.height as u32,
        pattern,
        pattern_dim,
        data: &mosaic(img, synthetic.cfa),
        black_levels: &[BLACK],
        black_repeat: (1, 1),
        white_level: WHITE,
        active_area: None,
        make: synthetic.make,
        model: synthetic.model,
        color_matrix: halid_core::color::REC2020.xyz_to_rgb(),
        captured: synthetic.captured,
        exposure: synthetic.exposure,
        preview: Some(Preview {
            width,
            height,
            rgb: &rgb,
        }),
    };
    write(path, &dng, Overwrite::Replace)
}

/// Small and sRGB-encoded to 8 bits, as a camera's preview shows it.
fn preview(img: &RgbImage) -> (u32, u32, Vec<u8>) {
    let small = LinearFrame::new(img.clone(), None, 1.0)
        .downsample(PREVIEW_LONG_EDGE)
        .image;
    let rgb = small
        .data
        .iter()
        .flatten()
        .map(|&v| (OutputSpace::Srgb.encode(v) * 255.0).round() as u8)
        .collect();
    (small.width as u32, small.height as u32, rgb)
}

/// 14-bit: 1 is the white level, and what's over it clips.
fn mosaic(img: &RgbImage, cfa: Cfa) -> Vec<u16> {
    let (pattern, (rows, cols)) = cfa.pattern();
    let (rows, cols) = (rows as usize, cols as usize);
    img.data
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (x, y) = (i % img.width, i / img.width);
            let v = p[pattern[(y % rows) * cols + x % cols] as usize];
            (BLACK as f32 + v * (WHITE - BLACK) as f32)
                .round()
                .clamp(0.0, WHITE as f32) as u16
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_linear_image_is_mosaicked_onto_its_cfa_and_clips_at_white() {
        let img = RgbImage::from_vec(
            2,
            2,
            vec![
                [0.0, 0.5, 1.0],
                [0.0, 0.5, 1.0],
                [0.0, 0.5, 1.0],
                [2.0, 2.0, 2.0],
            ],
        );
        // R G / G B, the last over white.
        assert_eq!(mosaic(&img, Cfa::Bayer), [BLACK, 8448, 8448, WHITE]);
    }

    #[test]
    fn a_dngs_ifds_and_values_start_on_a_word_boundary() {
        let dir = tempfile::tempdir().unwrap();
        // A preview of an odd length, and models of both lengths' parity.
        let img = RgbImage::from_vec(3, 1, vec![[0.5; 3]; 3]);
        for model in ["G9", "G9X"] {
            let p = dir.path().join(format!("{model}.dng"));
            let synthetic = Synthetic {
                cfa: Cfa::Bayer,
                make: "Halid",
                model,
                captured: Some("2026:11:26 10:00:00"),
                exposure: None,
            };
            write_linear(&p, &img, &synthetic).unwrap();
            crate::metadata::tests::assert_word_aligned(&std::fs::read(&p).unwrap());
        }
    }
}
