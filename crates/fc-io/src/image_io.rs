//! 16-bit TIFF and 8-bit JPEG output with embedded ICC profiles
//! (FR-EXP-01/02), plus a TIFF reader for golden comparisons.

use std::io::{self, Seek, Write};
use std::path::Path;

use tiff::encoder::TiffEncoder;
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

/// Target uncompressed strip size. Strips are compressed independently and
/// in parallel, so this also sets the parallelism (≈ 140 strips for 24 MP).
const STRIP_BYTES: usize = 1 << 20;

/// Encode interleaved 16-bit RGB as TIFF into `w`.
pub fn encode_tiff16<W: Write + Seek>(w: W, width: u32, height: u32, rgb: &[u16], icc: Option<&[u8]>, compression: TiffCompression) -> io::Result<()> {
    assert_eq!(rgb.len(), width as usize * height as usize * 3);
    let row_samples = width as usize * 3;
    encode_tiff16_with(w, width, height, icc, compression, |row0, out| {
        out.copy_from_slice(&rgb[row0 * row_samples..row0 * row_samples + out.len()]);
    })
}

/// Encode a 16-bit RGB TIFF whose pixels are produced strip by strip:
/// `fill(row0, out)` writes interleaved RGB for rows `row0..` into `out`
/// (a whole number of rows). No full-frame 16-bit buffer is ever held.
///
/// Strips are filled and Deflate-compressed in parallel (with the horizontal
/// differencing predictor), then laid out by the `tiff` crate's directory
/// writer. The `tiff` crate's own image encoder compresses strip by strip on
/// one thread, which took ≈ 2–4 s for a 24 MP frame and alone would miss
/// NFR-PERF-05 (< 2 s per export).
pub fn encode_tiff16_with<W: Write + Seek>(
    w: W,
    width: u32,
    height: u32,
    icc: Option<&[u8]>,
    compression: TiffCompression,
    fill: impl Fn(usize, &mut [u16]) + Sync,
) -> io::Result<()> {
    use rayon::prelude::*;
    use tiff::tags::{CompressionMethod, PhotometricInterpretation, PlanarConfiguration};

    let (wu, hu) = (width as usize, height as usize);
    let row_samples = wu * 3;
    let rows_per_strip = (STRIP_BYTES / (row_samples * 2)).clamp(1, hu.max(1));
    let strips: Vec<Vec<u8>> = (0..hu.div_ceil(rows_per_strip))
        .into_par_iter()
        .map(|strip| {
            let row0 = strip * rows_per_strip;
            let rows = rows_per_strip.min(hu - row0);
            let mut chunk = vec![0u16; rows * row_samples];
            fill(row0, &mut chunk);
            let chunk = &chunk[..];
            // Little-endian samples, as the encoder writes an "II" file.
            let mut bytes = Vec::with_capacity(chunk.len() * 2);
            match compression {
                TiffCompression::None => chunk.iter().for_each(|v| bytes.extend_from_slice(&v.to_le_bytes())),
                TiffCompression::Deflate => {
                    for row in chunk.chunks_exact(row_samples) {
                        // Predictor 2: each sample minus the same channel of
                        // the previous pixel, modulo 2^16.
                        for (i, v) in row.iter().enumerate() {
                            let d = if i >= 3 { v.wrapping_sub(row[i - 3]) } else { *v };
                            bytes.extend_from_slice(&d.to_le_bytes());
                        }
                    }
                }
            }
            match compression {
                TiffCompression::None => Ok(bytes),
                TiffCompression::Deflate => {
                    let mut z = flate2::write::ZlibEncoder::new(Vec::with_capacity(bytes.len() / 2), flate2::Compression::new(6));
                    z.write_all(&bytes)?;
                    z.finish()
                }
            }
        })
        .collect::<io::Result<_>>()?;

    let mut enc = TiffEncoder::new(w).map_err(to_io)?;
    let mut dir = enc.image_directory().map_err(to_io)?;
    let mut offsets = Vec::with_capacity(strips.len());
    let mut counts = Vec::with_capacity(strips.len());
    for strip in &strips {
        let offset = dir.write_data(&strip[..]).map_err(to_io)?;
        offsets.push(u32::try_from(offset).map_err(|_| io::Error::other("TIFF larger than 4 GiB"))?);
        counts.push(strip.len() as u32);
    }
    dir.write_tag(Tag::ImageWidth, width).map_err(to_io)?;
    dir.write_tag(Tag::ImageLength, height).map_err(to_io)?;
    dir.write_tag(Tag::BitsPerSample, &[16u16, 16, 16][..]).map_err(to_io)?;
    let method = match compression {
        TiffCompression::None => CompressionMethod::None,
        TiffCompression::Deflate => CompressionMethod::Deflate,
    };
    dir.write_tag(Tag::Compression, method.to_u16()).map_err(to_io)?;
    dir.write_tag(Tag::PhotometricInterpretation, PhotometricInterpretation::RGB.to_u16()).map_err(to_io)?;
    dir.write_tag(Tag::StripOffsets, &offsets[..]).map_err(to_io)?;
    dir.write_tag(Tag::SamplesPerPixel, 3u16).map_err(to_io)?;
    dir.write_tag(Tag::RowsPerStrip, rows_per_strip as u32).map_err(to_io)?;
    dir.write_tag(Tag::StripByteCounts, &counts[..]).map_err(to_io)?;
    dir.write_tag(Tag::PlanarConfiguration, PlanarConfiguration::Chunky.to_u16()).map_err(to_io)?;
    // Required for baseline RGB by TIFF 6.0. Scans have no meaningful print
    // size; 300 dpi is the usual placeholder.
    dir.write_tag(Tag::XResolution, tiff::encoder::Rational { n: 300, d: 1 }).map_err(to_io)?;
    dir.write_tag(Tag::YResolution, tiff::encoder::Rational { n: 300, d: 1 }).map_err(to_io)?;
    dir.write_tag(Tag::ResolutionUnit, tiff::tags::ResolutionUnit::Inch.to_u16()).map_err(to_io)?;
    if compression == TiffCompression::Deflate {
        dir.write_tag(Tag::Predictor, Predictor::Horizontal.to_u16()).map_err(to_io)?;
    }
    dir.write_tag(Tag::Software, concat!("film-converter ", env!("CARGO_PKG_VERSION"))).map_err(to_io)?;
    if let Some(icc) = icc {
        // ICC profiles are type UNDEFINED (TIFF/EP, ICC.1 Annex B).
        let entry = dir.write_entry_bytes(Type::UNDEFINED, icc).map_err(to_io)?;
        dir.extend_from(&[(Tag::IccProfile, entry)].into_iter().collect());
    }
    dir.finish().map_err(to_io)
}

/// Write a 16-bit RGB TIFF atomically.
pub fn write_tiff16(path: &Path, width: u32, height: u32, rgb: &[u16], icc: Option<&[u8]>, compression: TiffCompression, overwrite: Overwrite) -> io::Result<()> {
    write_atomic(path, overwrite, |w| encode_tiff16(w, width, height, rgb, icc, compression))
}

/// Write a 16-bit RGB TIFF atomically, rendering strip by strip (see
/// [`encode_tiff16_with`]).
pub fn write_tiff16_with(
    path: &Path,
    width: u32,
    height: u32,
    icc: Option<&[u8]>,
    compression: TiffCompression,
    overwrite: Overwrite,
    fill: impl Fn(usize, &mut [u16]) + Sync,
) -> io::Result<()> {
    write_atomic(path, overwrite, |w| encode_tiff16_with(w, width, height, icc, compression, fill))
}

/// Write an 8-bit RGB JPEG atomically.
pub fn write_jpeg(path: &Path, width: u32, height: u32, rgb: &[u8], quality: u8, icc: Option<&[u8]>, overwrite: Overwrite) -> io::Result<()> {
    let out = encode_jpeg(width, height, rgb, quality, icc)?;
    write_atomic(path, overwrite, |w| w.write_all(&out))
}

/// Encode a mask as a PNG in memory: white, `alpha` its coverage, one byte
/// per pixel (the clipping warnings' masks, §9.4).
pub fn encode_png_mask(width: u32, height: u32, alpha: &[u8]) -> io::Result<Vec<u8>> {
    use std::io::Write;
    assert_eq!(alpha.len(), width as usize * height as usize, "one byte per pixel");
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc = flate2::Crc::new();
        crc.update(kind);
        crc.update(data);
        out.extend_from_slice(&crc.sum().to_be_bytes());
    }
    // Grey and alpha, 8 bits each: every row a filter byte (none), then its pixels.
    let mut raw = Vec::with_capacity(alpha.len() * 2 + height as usize);
    for row in alpha.chunks(width.max(1) as usize) {
        raw.push(0);
        for &a in row {
            raw.extend_from_slice(&[255, a]);
        }
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(&raw)?;
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 4, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z.finish()?);
    chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

/// Encode 8-bit RGB as a JPEG in memory (previews, §9.4).
pub fn encode_jpeg(width: u32, height: u32, rgb: &[u8], quality: u8, icc: Option<&[u8]>) -> io::Result<Vec<u8>> {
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
    Ok(out)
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

    #[test]
    fn a_png_mask_is_white_with_its_alpha() {
        let png = encode_png_mask(2, 1, &[0, 255]).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        // IHDR: 2 × 1, 8-bit grey and alpha, and its CRC.
        assert_eq!(&png[8..33], &[0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 0, 2, 0, 0, 0, 1, 8, 4, 0, 0, 0, 0x5e, 0x2b, 0xb7, 0x01]);
        let idat_len = u32::from_be_bytes(png[33..37].try_into().unwrap()) as usize;
        assert_eq!(&png[37..41], b"IDAT");
        let mut raw = Vec::new();
        use std::io::Read;
        flate2::read::ZlibDecoder::new(&png[41..41 + idat_len]).read_to_end(&mut raw).unwrap();
        assert_eq!(raw, [0, 255, 0, 255, 255], "no filter, then grey and alpha per pixel");
        assert_eq!(&png[png.len() - 12..], &[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82]);
    }
    use super::*;
    use fc_core::OutputSpace;

    #[test]
    fn tiff_round_trip_with_icc() {
        let dir = tempfile::tempdir().unwrap();
        // Tall enough for several strips, with a partial last strip.
        let (w, h) = (1501u32, 523u32);
        let rgb: Vec<u16> = (0..w * h * 3).map(|i| (i.wrapping_mul(2_654_435_761) >> 16) as u16).collect();
        let icc = crate::icc::icc_bytes(OutputSpace::ProPhoto).unwrap();
        for compression in [TiffCompression::None, TiffCompression::Deflate] {
            let p = dir.path().join(format!("{compression:?}.tif"));
            write_tiff16(&p, w, h, &rgb, Some(&icc), compression, Overwrite::Refuse).unwrap();
            let back = read_tiff16(&p).unwrap();
            assert_eq!((back.width, back.height), (w, h));
            assert_eq!(back.rgb, rgb);
            assert_eq!(back.icc.as_deref(), Some(&icc[..]));
            let mut dec = tiff::decoder::Decoder::new(std::fs::File::open(&p).unwrap()).unwrap();
            assert_eq!(dec.get_tag_u32(Tag::ResolutionUnit).unwrap(), 2);
            assert!(dec.find_tag(Tag::XResolution).unwrap().is_some() && dec.find_tag(Tag::YResolution).unwrap().is_some());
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
