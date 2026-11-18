//! A minimal DNG writer for **synthetic** CFA fixtures (golden tests,
//! decoder tests and benchmarks). It writes one uncompressed 16-bit CFA
//! image with just the tags a DNG reader needs. It is not an export format.

use std::io::{self, Write};
use std::path::Path;

use halid_core::model::Exposure;
use halid_core::RgbImage;

use crate::atomic::{write_atomic, Overwrite};

#[derive(Clone, Debug)]
pub struct CfaDng<'a> {
    pub width: u32,
    pub height: u32,
    /// CFA pattern colours (0 = R, 1 = G, 2 = B), row-major,
    /// `pattern_dim = (rows, cols)`. As in DNG, the pattern starts at the
    /// active area's top-left corner.
    pub pattern: &'a [u8],
    pub pattern_dim: (u16, u16),
    /// Mosaic samples, row-major, `width × height`.
    pub data: &'a [u16],
    /// Black level repeat pattern, `black_repeat = (rows, cols)`, anchored
    /// at the active area's top-left corner (DNG `BlackLevelRepeatDim`).
    pub black_levels: &'a [u16],
    pub black_repeat: (u16, u16),
    pub white_level: u16,
    /// DNG `ActiveArea` (top, left, bottom, right); `None` = whole image.
    pub active_area: Option<[u32; 4]>,
    pub make: &'a str,
    pub model: &'a str,
    /// XYZ→camera, D65 (DNG `ColorMatrix1` with `CalibrationIlluminant1` =
    /// D65).
    pub color_matrix: [[f64; 3]; 3],
    /// EXIF `DateTimeOriginal`, "YYYY:MM:DD HH:MM:SS" (TIFF/EP puts it in
    /// IFD 0).
    pub captured: Option<&'a str>,
    /// EXIF `ExposureTime`, `FNumber` and `ISOSpeedRatings` (in IFD 0 too).
    pub exposure: Option<Exposure>,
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

/// The colour filter array a synthetic RAW is mosaicked onto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cfa {
    Bayer,
    XTrans,
}

impl Cfa {
    /// Its pattern, row-major, and the pattern's size (rows, cols).
    pub fn pattern(self) -> (&'static [u8], (u16, u16)) {
        match self {
            Cfa::Bayer => (&BAYER_RGGB, (2, 2)),
            Cfa::XTrans => (&XTRANS, (6, 6)),
        }
    }
}

/// What a synthetic RAW written by [`write_linear`] says of itself.
#[derive(Clone, Copy, Debug)]
pub struct Synthetic<'a> {
    pub cfa: Cfa,
    pub make: &'a str,
    pub model: &'a str,
    /// EXIF `DateTimeOriginal`, as in [`CfaDng::captured`].
    pub captured: Option<&'a str>,
    /// How it was exposed, as in [`CfaDng::exposure`].
    pub exposure: Option<Exposure>,
}

/// The levels [`write_linear`] writes: a 14-bit RAW.
const BLACK: u16 = 512;
const WHITE: u16 = 16383;

enum Val {
    Byte(Vec<u8>),
    Ascii(String),
    Short(Vec<u16>),
    Long(Vec<u32>),
    Rational(Vec<(u32, u32)>),
    SRational(Vec<(i32, i32)>),
}

impl Val {
    fn type_and_count(&self) -> (u16, u32) {
        match self {
            Val::Byte(v) => (1, v.len() as u32),
            Val::Ascii(s) => (2, s.len() as u32 + 1),
            Val::Short(v) => (3, v.len() as u32),
            Val::Long(v) => (4, v.len() as u32),
            Val::Rational(v) => (5, v.len() as u32),
            Val::SRational(v) => (10, v.len() as u32),
        }
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Val::Byte(v) => out.extend_from_slice(v),
            Val::Ascii(s) => {
                out.extend_from_slice(s.as_bytes());
                out.push(0);
            }
            Val::Short(v) => v
                .iter()
                .for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
            Val::Long(v) => v
                .iter()
                .for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
            Val::Rational(v) => v.iter().for_each(|(n, d)| {
                out.extend_from_slice(&n.to_le_bytes());
                out.extend_from_slice(&d.to_le_bytes());
            }),
            Val::SRational(v) => v.iter().for_each(|(n, d)| {
                out.extend_from_slice(&n.to_le_bytes());
                out.extend_from_slice(&d.to_le_bytes());
            }),
        }
        out
    }
}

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
    let strip_bytes = (d.data.len() * 2) as u32;
    let srational = |v: f64| ((v * 1_000_000.0).round() as i32, 1_000_000);
    let cm: Vec<(i32, i32)> = d
        .color_matrix
        .iter()
        .flatten()
        .map(|&v| srational(v))
        .collect();
    // The strip offset is patched once the IFD size is known.
    let mut entries: Vec<(u16, Val)> = vec![
        (254, Val::Long(vec![0])),
        (256, Val::Long(vec![d.width])),
        (257, Val::Long(vec![d.height])),
        (258, Val::Short(vec![16])),
        (259, Val::Short(vec![1])),
        (262, Val::Short(vec![32803])),
        (271, Val::Ascii(d.make.to_string())),
        (272, Val::Ascii(d.model.to_string())),
        (273, Val::Long(vec![0])),
        (274, Val::Short(vec![1])),
        (277, Val::Short(vec![1])),
        (278, Val::Long(vec![d.height])),
        (279, Val::Long(vec![strip_bytes])),
        (284, Val::Short(vec![1])),
        (305, Val::Ascii("Halid synthetic fixture".into())),
        (33421, Val::Short(vec![d.pattern_dim.0, d.pattern_dim.1])),
        (33422, Val::Byte(d.pattern.to_vec())),
        (50706, Val::Byte(vec![1, 4, 0, 0])),
        (50707, Val::Byte(vec![1, 1, 0, 0])),
        (50708, Val::Ascii(format!("{} {}", d.make, d.model))),
        (50710, Val::Byte(vec![0, 1, 2])),
        (50711, Val::Short(vec![1])),
        (50713, Val::Short(vec![d.black_repeat.0, d.black_repeat.1])),
        (50714, Val::Short(d.black_levels.to_vec())),
        (50717, Val::Short(vec![d.white_level])),
        (50721, Val::SRational(cm)),
        (50728, Val::Rational(vec![(1, 1), (1, 1), (1, 1)])),
        (50778, Val::Short(vec![21])),
    ];
    if let Some(area) = d.active_area {
        entries.push((50829, Val::Long(area.to_vec())));
    }
    if let Some(t) = d.captured {
        entries.push((36867, Val::Ascii(t.to_string())));
    }
    if let Some(e) = d.exposure {
        let rational = |v: f32| ((v as f64 * 1_000_000.0).round() as u32, 1_000_000);
        entries.push((33434, Val::Rational(vec![rational(e.time)])));
        entries.extend(
            e.aperture
                .map(|n| (33437, Val::Rational(vec![rational(n)]))),
        );
        entries.extend(
            e.iso
                .map(|iso| (34855, Val::Short(vec![iso.min(u16::MAX as u32) as u16]))),
        );
    }
    entries.sort_by_key(|(t, _)| *t);

    let ifd_offset = 8u32;
    let ifd_size = 2 + entries.len() as u32 * 12 + 4;
    let mut extra: Vec<u8> = Vec::new();
    let extra_start = ifd_offset + ifd_size;
    // Lay out out-of-line values first so we know where the strip goes.
    let mut inline: Vec<[u8; 4]> = Vec::new();
    let mut offsets: Vec<Option<u32>> = Vec::new();
    for (_, v) in &entries {
        let b = v.bytes();
        if b.len() <= 4 {
            let mut a = [0u8; 4];
            a[..b.len()].copy_from_slice(&b);
            inline.push(a);
            offsets.push(None);
        } else {
            if extra.len() % 2 == 1 {
                extra.push(0);
            }
            offsets.push(Some(extra_start + extra.len() as u32));
            inline.push([0; 4]);
            extra.extend_from_slice(&b);
        }
    }
    if extra.len() % 2 == 1 {
        extra.push(0);
    }
    let strip_offset = extra_start + extra.len() as u32;

    let mut out = Vec::with_capacity(strip_offset as usize + strip_bytes as usize);
    out.extend_from_slice(b"II");
    out.extend_from_slice(&42u16.to_le_bytes());
    out.extend_from_slice(&ifd_offset.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for (i, (tag, v)) in entries.iter().enumerate() {
        let (ty, count) = v.type_and_count();
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&ty.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        if *tag == 273 {
            out.extend_from_slice(&strip_offset.to_le_bytes());
        } else if let Some(off) = offsets[i] {
            out.extend_from_slice(&off.to_le_bytes());
        } else {
            out.extend_from_slice(&inline[i]);
        }
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&extra);
    for v in d.data {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

pub fn write(path: &Path, d: &CfaDng, overwrite: Overwrite) -> io::Result<()> {
    let bytes = encode(d);
    write_atomic(path, overwrite, |w| w.write_all(&bytes))
}

/// Mosaic a linear image onto its CFA and write it, atomically, as a 14-bit
/// DNG whose camera primaries are Rec.2020: stage 9's matrix is then the
/// identity.
pub fn write_linear(path: &Path, img: &RgbImage, synthetic: &Synthetic) -> io::Result<()> {
    let (pattern, pattern_dim) = synthetic.cfa.pattern();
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
    };
    write(path, &dng, Overwrite::Replace)
}

/// Each pixel's channel under the CFA, as a 14-bit value: 1 is the white
/// level, and what is over it clips.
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
    fn header_and_entry_count() {
        let data = vec![1000u16; 8 * 6];
        let d = CfaDng {
            width: 8,
            height: 6,
            pattern: &BAYER_RGGB,
            pattern_dim: (2, 2),
            data: &data,
            black_levels: &[0],
            black_repeat: (1, 1),
            white_level: 4095,
            active_area: None,
            make: "Synthetic",
            model: "Bayer",
            color_matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            captured: None,
            exposure: None,
        };
        let b = encode(&d);
        assert_eq!(&b[..4], b"II*\0");
        assert_eq!(b.len() % 2, 0);
        // The strip is at the end.
        assert_eq!(&b[b.len() - 2..], &1000u16.to_le_bytes());
    }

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
}
