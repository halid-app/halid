//! 16-bit TIFF and 8-bit JPEG output with embedded ICC profiles
//! (FR-EXP-01/02), plus a TIFF reader for golden comparisons.

use std::io::{self, Seek, Write};
use std::path::Path;

use tiff::encoder::{colortype, compression::DeflateLevel, Compression, TiffEncoder};
use tiff::tags::{Predictor, Tag, Type};

use crate::atomic::{write_atomic, Overwrite};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TiffCompression {
    None,
    #[default]
    Deflate,
}

fn to_io(e: tiff::TiffError) -> io::Error {
    match e {
        tiff::TiffError::IoError(e) => e,
        other => io::Error::other(other.to_string()),
    }
}

/// Encode interleaved 16-bit RGB as TIFF into `w`.
pub fn encode_tiff16<W: Write + Seek>(w: W, width: u32, height: u32, rgb: &[u16], icc: Option<&[u8]>, compression: TiffCompression) -> io::Result<()> {
    assert_eq!(rgb.len(), width as usize * height as usize * 3);
    let enc = TiffEncoder::new(w).map_err(to_io)?;
    let mut enc = match compression {
        TiffCompression::None => enc,
        TiffCompression::Deflate => enc.with_compression(Compression::Deflate(DeflateLevel::Balanced)).with_predictor(Predictor::Horizontal),
    };
    let mut image = enc.new_image::<colortype::RGB16>(width, height).map_err(to_io)?;
    {
        let dir = image.encoder();
        dir.write_tag(Tag::Software, concat!("film-converter ", env!("CARGO_PKG_VERSION"))).map_err(to_io)?;
        if let Some(icc) = icc {
            // ICC profiles are type UNDEFINED (TIFF/EP, ICC.1 Annex B).
            let entry = dir.write_entry_bytes(Type::UNDEFINED, icc).map_err(to_io)?;
            dir.extend_from(&[(Tag::IccProfile, entry)].into_iter().collect());
        }
    }
    image.write_data(rgb).map_err(to_io)
}

/// Write a 16-bit RGB TIFF atomically.
pub fn write_tiff16(path: &Path, width: u32, height: u32, rgb: &[u16], icc: Option<&[u8]>, compression: TiffCompression, overwrite: Overwrite) -> io::Result<()> {
    // The TIFF encoder needs `Seek`, so encode into memory first.
    let mut buf = io::Cursor::new(Vec::with_capacity(rgb.len() * 2 + 4096));
    encode_tiff16(&mut buf, width, height, rgb, icc, compression)?;
    write_atomic(path, overwrite, |w| w.write_all(buf.get_ref()))
}

/// Write an 8-bit RGB JPEG atomically.
pub fn write_jpeg(path: &Path, width: u32, height: u32, rgb: &[u8], quality: u8, icc: Option<&[u8]>, overwrite: Overwrite) -> io::Result<()> {
    assert_eq!(rgb.len(), width as usize * height as usize * 3);
    let (w16, h16) = (u16::try_from(width), u16::try_from(height));
    let (Ok(w16), Ok(h16)) = (w16, h16) else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "JPEG is limited to 65535 pixels per side"));
    };
    let mut out = Vec::with_capacity(rgb.len() / 4);
    let mut enc = jpeg_encoder::Encoder::new(&mut out, quality.clamp(1, 100));
    if let Some(icc) = icc {
        enc.add_icc_profile(icc).map_err(|e| io::Error::other(e.to_string()))?;
    }
    enc.encode(rgb, w16, h16, jpeg_encoder::ColorType::Rgb).map_err(|e| io::Error::other(e.to_string()))?;
    write_atomic(path, overwrite, |w| w.write_all(&out))
}

/// A decoded 16-bit RGB TIFF.
#[derive(Clone, Debug, PartialEq)]
pub struct Tiff16 {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u16>,
    pub icc: Option<Vec<u8>>,
}

/// Read a 16-bit RGB TIFF (golden references and round-trip tests).
pub fn read_tiff16(path: &Path) -> io::Result<Tiff16> {
    let file = io::BufReader::new(std::fs::File::open(path)?);
    let mut dec = tiff::decoder::Decoder::new(file).map_err(to_io)?;
    let (width, height) = dec.dimensions().map_err(to_io)?;
    let ct = dec.colortype().map_err(to_io)?;
    if ct != tiff::ColorType::RGB(16) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("{}: expected 16-bit RGB, got {ct:?}", path.display())));
    }
    let icc = dec.get_tag_u8_vec(Tag::IccProfile).ok();
    let rgb = match dec.read_image().map_err(to_io)? {
        tiff::decoder::DecodingResult::U16(v) => v,
        _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected sample type")),
    };
    Ok(Tiff16 { width, height, rgb, icc })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fc_core::OutputSpace;

    #[test]
    fn tiff_round_trip_with_icc() {
        let dir = tempfile::tempdir().unwrap();
        let (w, h) = (37u32, 21u32);
        let rgb: Vec<u16> = (0..w * h * 3).map(|i| (i * 977 % 65536) as u16).collect();
        let icc = crate::icc::icc_bytes(OutputSpace::ProPhoto).unwrap();
        for compression in [TiffCompression::None, TiffCompression::Deflate] {
            let p = dir.path().join(format!("{compression:?}.tif"));
            write_tiff16(&p, w, h, &rgb, Some(&icc), compression, Overwrite::Refuse).unwrap();
            let back = read_tiff16(&p).unwrap();
            assert_eq!((back.width, back.height), (w, h));
            assert_eq!(back.rgb, rgb);
            assert_eq!(back.icc.as_deref(), Some(&icc[..]));
            // Refuses to overwrite.
            assert!(write_tiff16(&p, w, h, &rgb, None, compression, Overwrite::Refuse).is_err());
        }
    }

    #[test]
    fn jpeg_has_icc_app2_segment() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.jpg");
        let rgb = vec![128u8; 64 * 48 * 3];
        let icc = crate::icc::icc_bytes(OutputSpace::Srgb).unwrap();
        write_jpeg(&p, 64, 48, &rgb, 90, Some(&icc), Overwrite::Refuse).unwrap();
        let bytes = std::fs::read(&p).unwrap();
        assert_eq!(&bytes[..2], &[0xFF, 0xD8]);
        let marker = b"ICC_PROFILE\0";
        assert!(bytes.windows(marker.len()).any(|w| w == marker), "APP2 ICC_PROFILE marker present");
    }
}
