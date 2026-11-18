//! 16-bit TIFF and 8-bit JPEG output with an embedded ICC profile, EXIF and
//! XMP (FR-EXP-01, -02, -07; [`crate::metadata`]), in RGB or, for B&W
//! frames, greyscale; plus a TIFF reader for golden comparisons.

use std::io::{self, Seek, Write};
use std::path::Path;

pub use halid_core::Channels;

use tiff::encoder::TiffEncoder;
use tiff::tags::{
    CompressionMethod, PhotometricInterpretation, PlanarConfiguration, Predictor, Tag, Type,
};
use tiff::TiffResult;

use crate::metadata::{self, Embedded};

/// A TIFF's compression: the export settings' own (FR-EXP-01).
pub use halid_core::model::TiffCompression;

pub(crate) fn to_io(e: tiff::TiffError) -> io::Error {
    match e {
        tiff::TiffError::IoError(e) => e,
        other => io::Error::other(other.to_string()),
    }
}

/// A picture's size, and the samples each pixel has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub width: u32,
    pub height: u32,
    pub channels: Channels,
}

impl Layout {
    pub const fn rgb(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            channels: Channels::Rgb,
        }
    }

    pub fn row_samples(self) -> usize {
        self.width as usize * self.channels.count()
    }

    pub fn samples(self) -> usize {
        self.row_samples() * self.height as usize
    }
}

/// Target uncompressed strip size. Strips are compressed independently and
/// in parallel, so this also sets the parallelism (≈ 140 strips for 24 MP).
const STRIP_BYTES: usize = 1 << 20;

/// Encode interleaved 16-bit samples as TIFF into `w`.
pub fn encode_tiff16<W: Write + Seek>(
    w: W,
    layout: Layout,
    samples: &[u16],
    embedded: &Embedded,
    compression: TiffCompression,
) -> io::Result<()> {
    assert_eq!(samples.len(), layout.samples());
    let row_samples = layout.row_samples();
    encode_tiff16_with(w, layout, embedded, compression, |row0, out| {
        out.copy_from_slice(&samples[row0 * row_samples..row0 * row_samples + out.len()]);
        Ok(())
    })
}

/// The TIFFs' Deflate level. Film scans are grainy, so their 16-bit
/// samples hardly compress at any level: on a real roll, level 1 writes the
/// same size as level 6 in 60% of the time (docs/performance.md).
const DEFLATE_LEVEL: u32 = 1;

/// Encode a 16-bit TIFF, RGB or greyscale, whose pixels are produced strip
/// by strip: `fill(row0, out)` writes interleaved samples for rows `row0..`
/// into `out` (a whole number of rows). No full-frame 16-bit buffer is ever
/// held. An error from `fill` (a cancelled export, say) stops the encoding.
///
/// Strips are filled and Deflate-compressed in parallel (with the horizontal
/// differencing predictor), then laid out by the `tiff` crate's directory
/// writer. The `tiff` crate's own image encoder compresses strip by strip on
/// one thread, which took ≈ 2–4 s for a 24 MP frame and alone would miss
/// NFR-PERF-05 (< 2 s per export).
pub fn encode_tiff16_with<W: Write + Seek>(
    w: W,
    layout: Layout,
    embedded: &Embedded,
    compression: TiffCompression,
    fill: impl Fn(usize, &mut [u16]) -> io::Result<()> + Sync,
) -> io::Result<()> {
    use rayon::prelude::*;

    let hu = layout.height as usize;
    let row_samples = layout.row_samples();
    let rows_per_strip = (STRIP_BYTES / (row_samples * 2)).clamp(1, hu.max(1));
    let strips: Vec<Vec<u8>> = (0..hu.div_ceil(rows_per_strip))
        .into_par_iter()
        .map(|strip| {
            let row0 = strip * rows_per_strip;
            let rows = rows_per_strip.min(hu - row0);
            let mut chunk = vec![0u16; rows * row_samples];
            fill(row0, &mut chunk)?;
            encode_strip(&chunk, row_samples, layout.channels.count(), compression)
        })
        .collect::<io::Result<_>>()?;
    write_directory(w, layout, embedded, compression, rows_per_strip, &strips).map_err(to_io)
}

/// A strip's interleaved samples as the file holds them, `n` per pixel:
/// little-endian, as the encoder writes an "II" file, and for Deflate
/// through the predictor first.
fn encode_strip(
    chunk: &[u16],
    row_samples: usize,
    n: usize,
    compression: TiffCompression,
) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(chunk.len() * 2);
    match compression {
        TiffCompression::None => {
            chunk
                .iter()
                .for_each(|v| bytes.extend_from_slice(&v.to_le_bytes()));
            Ok(bytes)
        }
        TiffCompression::Deflate => {
            for row in chunk.chunks_exact(row_samples) {
                // Predictor 2: each sample minus the same channel of the
                // previous pixel, modulo 2^16.
                for (i, v) in row.iter().enumerate() {
                    let d = if i >= n {
                        v.wrapping_sub(row[i - n])
                    } else {
                        *v
                    };
                    bytes.extend_from_slice(&d.to_le_bytes());
                }
            }
            let mut z = flate2::write::ZlibEncoder::new(
                Vec::with_capacity(bytes.len() / 2),
                flate2::Compression::new(DEFLATE_LEVEL),
            );
            z.write_all(&bytes)?;
            z.finish()
        }
    }
}

/// The tags that say how a TIFF's strips are compressed: the method, and
/// the predictor its samples went through, if any.
fn compression_tags(compression: TiffCompression) -> (CompressionMethod, Option<Predictor>) {
    match compression {
        TiffCompression::None => (CompressionMethod::None, None),
        TiffCompression::Deflate => (CompressionMethod::Deflate, Some(Predictor::Horizontal)),
    }
}

/// The file around its encoded `strips`: the EXIF IFD, the strips, and the
/// image's IFD with what [`Embedded`] has.
fn write_directory<W: Write + Seek>(
    w: W,
    layout: Layout,
    embedded: &Embedded,
    compression: TiffCompression,
    rows_per_strip: usize,
    strips: &[Vec<u8>],
) -> TiffResult<()> {
    let Layout {
        width,
        height,
        channels,
    } = layout;
    let n = channels.count();
    let mut enc = TiffEncoder::new(w)?;
    // The EXIF IFD goes first: the image's IFD points to it.
    let exif_ifd = embedded
        .exif
        .map(|exif| metadata::write_exif_ifd(&mut enc, exif))
        .transpose()?;
    let mut dir = enc.image_directory()?;
    let mut offsets = Vec::with_capacity(strips.len());
    let mut counts = Vec::with_capacity(strips.len());
    for strip in strips {
        let offset = dir.write_data(&strip[..])?;
        offsets
            .push(u32::try_from(offset).map_err(|_| io::Error::other("TIFF larger than 4 GiB"))?);
        counts.push(strip.len() as u32);
    }
    let (method, predictor) = compression_tags(compression);
    dir.write_tag(Tag::ImageWidth, width)?;
    dir.write_tag(Tag::ImageLength, height)?;
    dir.write_tag(Tag::BitsPerSample, &[16u16, 16, 16][..n])?;
    dir.write_tag(Tag::Compression, method.to_u16())?;
    let photometric = match channels {
        Channels::Rgb => PhotometricInterpretation::RGB,
        Channels::Grey => PhotometricInterpretation::BlackIsZero,
    };
    dir.write_tag(Tag::PhotometricInterpretation, photometric.to_u16())?;
    dir.write_tag(Tag::StripOffsets, &offsets[..])?;
    dir.write_tag(Tag::SamplesPerPixel, n as u16)?;
    dir.write_tag(Tag::RowsPerStrip, rows_per_strip as u32)?;
    dir.write_tag(Tag::StripByteCounts, &counts[..])?;
    dir.write_tag(
        Tag::PlanarConfiguration,
        PlanarConfiguration::Chunky.to_u16(),
    )?;
    // Required for baseline RGB by TIFF 6.0. Scans have no meaningful print
    // size; 300 dpi is the usual placeholder.
    dir.write_tag(Tag::XResolution, tiff::encoder::Rational { n: 300, d: 1 })?;
    dir.write_tag(Tag::YResolution, tiff::encoder::Rational { n: 300, d: 1 })?;
    dir.write_tag(
        Tag::ResolutionUnit,
        tiff::tags::ResolutionUnit::Inch.to_u16(),
    )?;
    if let Some(predictor) = predictor {
        dir.write_tag(Tag::Predictor, predictor.to_u16())?;
    }
    dir.write_tag(Tag::Software, metadata::SOFTWARE)?;
    if let Some(icc) = embedded.icc {
        // ICC profiles are type UNDEFINED (TIFF/EP, ICC.1 Annex B).
        let entry = dir.write_entry_bytes(Type::UNDEFINED, icc)?;
        dir.extend_from(&[(Tag::IccProfile, entry)].into_iter().collect());
    }
    if let Some(exif) = embedded.exif {
        metadata::write_camera(&mut dir, exif)?;
    }
    if let Some(pointer) = exif_ifd {
        dir.write_tag(Tag::ExifDirectory, pointer)?;
    }
    if let Some(xmp) = embedded.xmp {
        metadata::write_xmp(&mut dir, xmp)?;
    }
    dir.finish()
}

/// Encode a mask as a PNG in memory: white, `alpha` its coverage, one byte
/// per pixel (the clipping warnings' masks, §9.4).
pub fn encode_png_mask(width: u32, height: u32, alpha: &[u8]) -> io::Result<Vec<u8>> {
    use std::io::Write;
    assert_eq!(
        alpha.len(),
        width as usize * height as usize,
        "one byte per pixel"
    );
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
    Ok(png(width, height, PNG_GREY_ALPHA, &z.finish()?))
}

/// Encode 8-bit RGB, interleaved, as a PNG in memory, stored rather than
/// compressed: a preview goes to this machine's webview, every sample as
/// rendered, in about the time a copy takes (§9.4).
pub fn encode_png_rgb(width: u32, height: u32, rgb: &[u8]) -> io::Result<Vec<u8>> {
    assert_eq!(
        rgb.len(),
        width as usize * height as usize * 3,
        "three bytes per pixel"
    );
    let mut raw = Vec::with_capacity(rgb.len() + height as usize);
    for row in rgb.chunks(width.max(1) as usize * 3) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    Ok(png(width, height, PNG_RGB, &stored(&raw)))
}

/// `raw` as a zlib stream that stores it (RFC 1950, and RFC 1951's stored
/// blocks): copied in blocks of up to 64 KB, then its Adler-32. `flate2`'s
/// level 0 makes the same stream five times slower.
fn stored(raw: &[u8]) -> Vec<u8> {
    const BLOCK: usize = 65535;
    let mut out = Vec::with_capacity(raw.len() + raw.len() / BLOCK * 5 + 11);
    // Deflate with a 32 KB window, the fastest level: a multiple of 31.
    out.extend_from_slice(&[0x78, 0x01]);
    let blocks = raw.chunks(BLOCK).count().max(1);
    for (i, block) in raw
        .chunks(BLOCK)
        .chain(raw.is_empty().then_some(&[][..]))
        .enumerate()
    {
        let len = block.len() as u16;
        out.push(u8::from(i + 1 == blocks));
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

/// RFC 1950's checksum. 5552 bytes is the most `b` can sum before it must
/// be reduced to stay within 32 bits.
fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5552) {
        for &x in chunk {
            a += u32::from(x);
            b += a;
        }
        (a, b) = (a % MOD, b % MOD);
    }
    (b << 16) | a
}

/// PNG colour types.
const PNG_RGB: u8 = 2;
const PNG_GREY_ALPHA: u8 = 4;

/// A PNG of 8-bit samples of `colour` type: `idat` is its rows, each after
/// its filter byte, as a zlib stream.
fn png(width: u32, height: u32, colour: u8, idat: &[u8]) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc = flate2::Crc::new();
        crc.update(kind);
        crc.update(data);
        out.extend_from_slice(&crc.sum().to_be_bytes());
    }
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, colour, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", idat);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// Encode 8-bit samples, RGB or greyscale, as a JPEG in memory: the EXIF
/// first, then the ICC profile and the XMP, each in its APP segment. An XMP
/// packet too long for one segment (about 64 KB) is left out and logged.
pub fn encode_jpeg(
    layout: Layout,
    samples: &[u8],
    quality: u8,
    embedded: &Embedded,
) -> io::Result<Vec<u8>> {
    assert_eq!(samples.len(), layout.samples());
    let Layout {
        width,
        height,
        channels,
    } = layout;
    let (w16, h16) = (u16::try_from(width), u16::try_from(height));
    let (Ok(w16), Ok(h16)) = (w16, h16) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "JPEG is limited to 65535 pixels per side",
        ));
    };
    let mut out = Vec::with_capacity(samples.len() / 4);
    let mut enc = jpeg_encoder::Encoder::new(&mut out, quality.clamp(1, 100));
    let jpeg_error = |e: jpeg_encoder::EncodingError| io::Error::other(e.to_string());
    if let Some(exif) = embedded.exif {
        enc.add_exif_metadata(&metadata::exif_block(exif)?)
            .map_err(jpeg_error)?;
    }
    if let Some(icc) = embedded.icc {
        enc.add_icc_profile(icc).map_err(jpeg_error)?;
    }
    if let Some(xmp) = embedded.xmp {
        let segment = [metadata::XMP_JPEG_HEADER, xmp.as_bytes()].concat();
        if let Err(e) = enc.add_app_segment(1, segment) {
            ::log::warn!("left the XMP out of a JPEG: {e}");
        }
    }
    let color = match channels {
        Channels::Rgb => jpeg_encoder::ColorType::Rgb,
        Channels::Grey => jpeg_encoder::ColorType::Luma,
    };
    enc.encode(samples, w16, h16, color).map_err(jpeg_error)?;
    Ok(out)
}

/// A decoded 16-bit TIFF, RGB or greyscale.
#[derive(Clone, Debug, PartialEq)]
pub struct Tiff16 {
    pub layout: Layout,
    /// Interleaved samples, `layout.channels` per pixel.
    pub samples: Vec<u16>,
    pub icc: Option<Vec<u8>>,
}

impl Tiff16 {
    /// Its pixels as RGB: a greyscale file's as equal R, G and B.
    pub fn rgb(&self) -> Vec<u16> {
        match self.layout.channels {
            Channels::Rgb => self.samples.clone(),
            Channels::Grey => self.samples.iter().flat_map(|&v| [v; 3]).collect(),
        }
    }
}

/// Read a 16-bit TIFF, RGB or greyscale (golden references and round-trip
/// tests).
pub fn read_tiff16(path: &Path) -> io::Result<Tiff16> {
    let file = io::BufReader::new(std::fs::File::open(path)?);
    let mut dec = tiff::decoder::Decoder::new(file).map_err(to_io)?;
    let (width, height) = dec.dimensions().map_err(to_io)?;
    let channels = match dec.colortype().map_err(to_io)? {
        tiff::ColorType::RGB(16) => Channels::Rgb,
        tiff::ColorType::Gray(16) => Channels::Grey,
        ct => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{}: expected 16-bit RGB or grey, got {ct:?}",
                    path.display()
                ),
            ))
        }
    };
    let icc = dec.get_tag_u8_vec(Tag::IccProfile).ok();
    let samples = match dec.read_image().map_err(to_io)? {
        tiff::decoder::DecodingResult::U16(v) => v,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unexpected sample type",
            ))
        }
    };
    Ok(Tiff16 {
        layout: Layout {
            width,
            height,
            channels,
        },
        samples,
        icc,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atomic::{write_atomic, Overwrite};
    use halid_core::color::{delta_e_2000, mat_vec};
    use halid_core::render::{quantize_u16, ColorParams, OutputTransform};
    use halid_core::OutputSpace;
    use lcms2::{CIExyY, GlobalContext, Intent, PixelFormat, Profile, Transform};

    /// A 16-bit TIFF written atomically, as the export writes it.
    fn write_tiff16(
        path: &Path,
        layout: Layout,
        samples: &[u16],
        icc: Option<&[u8]>,
        compression: TiffCompression,
        overwrite: Overwrite,
    ) -> io::Result<()> {
        write_atomic(path, overwrite, |w| {
            encode_tiff16(
                w,
                layout,
                samples,
                &Embedded {
                    icc,
                    ..Embedded::NONE
                },
                compression,
            )
        })
    }

    /// An 8-bit JPEG written atomically.
    fn write_jpeg(
        path: &Path,
        layout: Layout,
        samples: &[u8],
        quality: u8,
        icc: Option<&[u8]>,
        overwrite: Overwrite,
    ) -> io::Result<()> {
        let out = encode_jpeg(
            layout,
            samples,
            quality,
            &Embedded {
                icc,
                ..Embedded::NONE
            },
        )?;
        write_atomic(path, overwrite, |w| w.write_all(&out))
    }

    #[test]
    fn a_png_mask_is_white_with_its_alpha() {
        let png = encode_png_mask(2, 1, &[0, 255]).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        // IHDR: 2 × 1, 8-bit grey and alpha, and its CRC.
        assert_eq!(
            &png[8..33],
            &[
                0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 0, 2, 0, 0, 0, 1, 8, 4, 0, 0, 0, 0x5e,
                0x2b, 0xb7, 0x01
            ]
        );
        let idat_len = u32::from_be_bytes(png[33..37].try_into().unwrap()) as usize;
        assert_eq!(&png[37..41], b"IDAT");
        let mut raw = Vec::new();
        use std::io::Read;
        flate2::read::ZlibDecoder::new(&png[41..41 + idat_len])
            .read_to_end(&mut raw)
            .unwrap();
        assert_eq!(
            raw,
            [0, 255, 0, 255, 255],
            "no filter, then grey and alpha per pixel"
        );
        assert_eq!(
            &png[png.len() - 12..],
            &[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82]
        );
    }

    #[test]
    fn a_stored_stream_is_its_bytes_in_blocks_and_their_checksum() {
        use std::io::Read;
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398, "RFC 1950's example");
        // More than one block, and none.
        for raw in [
            (0..200_000u32)
                .map(|i| (i * 31 % 256) as u8)
                .collect::<Vec<_>>(),
            Vec::new(),
        ] {
            let mut back = Vec::new();
            flate2::read::ZlibDecoder::new(&stored(&raw)[..])
                .read_to_end(&mut back)
                .unwrap();
            assert_eq!(back, raw);
        }
    }

    #[test]
    fn an_rgb_png_has_every_sample_as_it_was() {
        let rgb: Vec<u8> = (0..3 * 2 * 3).map(|i| i as u8 * 11).collect();
        let png = encode_png_rgb(3, 2, &rgb).unwrap();
        // IHDR: 3 × 2, 8-bit RGB.
        assert_eq!(&png[16..29], &[0, 0, 0, 3, 0, 0, 0, 2, 8, 2, 0, 0, 0]);
        let idat_len = u32::from_be_bytes(png[33..37].try_into().unwrap()) as usize;
        let mut raw = Vec::new();
        use std::io::Read;
        flate2::read::ZlibDecoder::new(&png[41..41 + idat_len])
            .read_to_end(&mut raw)
            .unwrap();
        let rows: Vec<&[u8]> = raw.chunks(1 + 9).collect();
        assert!(rows.iter().all(|r| r[0] == 0), "no filter");
        assert_eq!(
            rows.iter()
                .flat_map(|r| &r[1..])
                .copied()
                .collect::<Vec<_>>(),
            rgb
        );
    }

    #[test]
    fn tiff_round_trip_with_icc() {
        let dir = tempfile::tempdir().unwrap();
        for channels in [Channels::Rgb, Channels::Grey] {
            // Tall enough for several strips, with a partial last strip.
            let layout = Layout {
                width: 1501,
                height: 523,
                channels,
            };
            let samples: Vec<u16> = (0..layout.samples() as u32)
                .map(|i| (i.wrapping_mul(2_654_435_761) >> 16) as u16)
                .collect();
            let icc = crate::icc::icc_bytes(OutputSpace::ProPhoto, channels).unwrap();
            for compression in [TiffCompression::None, TiffCompression::Deflate] {
                let p = dir.path().join(format!("{channels:?}-{compression:?}.tif"));
                write_tiff16(
                    &p,
                    layout,
                    &samples,
                    Some(&icc),
                    compression,
                    Overwrite::Refuse,
                )
                .unwrap();
                let back = read_tiff16(&p).unwrap();
                assert_eq!(back.layout, layout);
                assert_eq!(back.samples, samples);
                assert_eq!(back.icc.as_deref(), Some(&icc[..]));
                let mut dec =
                    tiff::decoder::Decoder::new(std::fs::File::open(&p).unwrap()).unwrap();
                assert_eq!(dec.get_tag_u32(Tag::ResolutionUnit).unwrap(), 2);
                assert!(
                    dec.find_tag(Tag::XResolution).unwrap().is_some()
                        && dec.find_tag(Tag::YResolution).unwrap().is_some()
                );
                // Refuses to overwrite.
                assert!(
                    write_tiff16(&p, layout, &samples, None, compression, Overwrite::Refuse)
                        .is_err()
                );
            }
        }
    }

    #[test]
    fn a_grey_tiff_reads_back_as_rgb_with_equal_channels() {
        let t = Tiff16 {
            layout: Layout {
                width: 2,
                height: 1,
                channels: Channels::Grey,
            },
            samples: vec![7, 9],
            icc: None,
        };
        assert_eq!(t.rgb(), [7, 7, 7, 9, 9, 9]);
    }

    #[test]
    fn jpeg_has_icc_app2_segment_in_rgb_and_grey() {
        let dir = tempfile::tempdir().unwrap();
        for channels in [Channels::Rgb, Channels::Grey] {
            let p = dir.path().join(format!("{channels:?}.jpg"));
            let layout = Layout {
                width: 64,
                height: 48,
                channels,
            };
            let icc = crate::icc::icc_bytes(OutputSpace::Srgb, channels).unwrap();
            write_jpeg(
                &p,
                layout,
                &vec![128u8; layout.samples()],
                90,
                Some(&icc),
                Overwrite::Refuse,
            )
            .unwrap();
            let bytes = std::fs::read(&p).unwrap();
            assert_eq!(&bytes[..2], &[0xFF, 0xD8]);
            let marker = b"ICC_PROFILE\0";
            assert!(
                bytes.windows(marker.len()).any(|w| w == marker),
                "APP2 ICC_PROFILE marker present"
            );
            let decoded = image::load_from_memory(&bytes).unwrap();
            let want = match channels {
                Channels::Rgb => image::ColorType::Rgb8,
                Channels::Grey => image::ColorType::L8,
            };
            assert_eq!(decoded.color(), want);
        }
    }

    /// The APP segments of a JPEG, in order, up to its first scan.
    fn app_segments(jpeg: &[u8]) -> Vec<(u8, &[u8])> {
        let mut out = Vec::new();
        let mut i = 2;
        while jpeg[i] == 0xFF && jpeg[i + 1] != 0xDA {
            let len = u16::from_be_bytes([jpeg[i + 2], jpeg[i + 3]]) as usize;
            if (0xE0..=0xEF).contains(&jpeg[i + 1]) {
                out.push((jpeg[i + 1] - 0xE0, &jpeg[i + 4..i + 2 + len]));
            }
            i += 2 + len;
        }
        out
    }

    /// FR-EXP-07: the camera's EXIF and the roll's XMP are in the file, and
    /// it still reads as the same picture.
    #[test]
    fn a_tiff_carries_the_exif_and_the_xmp() {
        use crate::metadata::tests::{check_exif, first_ifd, ifd, roll, scan_exif};
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout {
            width: 300,
            height: 200,
            channels: Channels::Rgb,
        };
        let samples: Vec<u16> = (0..layout.samples() as u32)
            .map(|i| (i * 7) as u16)
            .collect();
        let icc = crate::icc::icc_bytes(OutputSpace::AdobeRgb, Channels::Rgb).unwrap();
        let (exif, xmp) = (scan_exif(), metadata::xmp(&roll(), 3));
        let p = dir.path().join("meta.tif");
        let embedded = Embedded {
            icc: Some(&icc),
            exif: Some(&exif),
            xmp: Some(&xmp),
        };
        write_atomic(&p, Overwrite::Refuse, |w| {
            encode_tiff16(w, layout, &samples, &embedded, TiffCompression::Deflate)
        })
        .unwrap();
        let back = read_tiff16(&p).unwrap();
        assert_eq!(
            (back.layout, &back.samples, back.icc.as_deref()),
            (layout, &samples, Some(&icc[..]))
        );
        let bytes = std::fs::read(&p).unwrap();
        let ifd0 = ifd(&bytes, first_ifd(&bytes));
        check_exif(&bytes, &ifd0);
        assert_eq!(ifd0[&700].0, 1, "XMP is BYTEs");
        assert_eq!(std::str::from_utf8(&ifd0[&700].2).unwrap(), xmp);
        assert!(
            ifd0.keys().copied().collect::<Vec<_>>().is_sorted(),
            "tags ascend"
        );
    }

    #[test]
    fn a_jpeg_carries_the_exif_first_then_the_profile_and_the_xmp() {
        use crate::metadata::tests::{check_exif, first_ifd, ifd, roll, scan_exif};
        let layout = Layout {
            width: 64,
            height: 48,
            channels: Channels::Grey,
        };
        let icc = crate::icc::icc_bytes(OutputSpace::Srgb, Channels::Grey).unwrap();
        let (exif, xmp) = (scan_exif(), metadata::xmp(&roll(), 3));
        let jpeg = encode_jpeg(
            layout,
            &vec![128u8; layout.samples()],
            90,
            &Embedded {
                icc: Some(&icc),
                exif: Some(&exif),
                xmp: Some(&xmp),
            },
        )
        .unwrap();
        let segments = app_segments(&jpeg);
        let numbers: Vec<u8> = segments.iter().map(|s| s.0).collect();
        assert_eq!(numbers, [0, 1, 2, 1], "JFIF, EXIF, the profile, XMP");
        let block = segments[1]
            .1
            .strip_prefix(b"Exif\0\0")
            .expect("an EXIF segment");
        check_exif(block, &ifd(block, first_ifd(block)));
        let packet = segments[3]
            .1
            .strip_prefix(metadata::XMP_JPEG_HEADER)
            .expect("an XMP segment");
        assert_eq!(std::str::from_utf8(packet).unwrap(), xmp);
        assert_eq!(
            image::load_from_memory(&jpeg).unwrap().color(),
            image::ColorType::L8
        );
    }

    #[test]
    fn an_xmp_too_long_for_a_jpeg_segment_is_left_out() {
        let layout = Layout {
            width: 16,
            height: 16,
            channels: Channels::Grey,
        };
        let xmp = "x".repeat(70_000);
        let jpeg = encode_jpeg(
            layout,
            &vec![0u8; layout.samples()],
            90,
            &Embedded {
                xmp: Some(&xmp),
                ..Embedded::NONE
            },
        )
        .unwrap();
        assert_eq!(
            app_segments(&jpeg).iter().map(|s| s.0).collect::<Vec<_>>(),
            [0]
        );
    }

    /// Lab (D50) through a profile, from samples in `format`.
    fn to_lab<T: Copy + lcms2::Pod>(
        profile: &Profile,
        format: PixelFormat,
        px: &[T],
    ) -> Vec<[f64; 3]> {
        let lab = Profile::new_lab4_context(
            GlobalContext::new(),
            &CIExyY {
                x: 0.3457,
                y: 0.3585,
                Y: 1.0,
            },
        )
        .unwrap();
        let xf: Transform<T, [f64; 3]> = Transform::new(
            profile,
            format,
            &lab,
            PixelFormat::Lab_DBL,
            Intent::RelativeColorimetric,
        )
        .unwrap();
        let mut out = vec![[0f64; 3]; px.len()];
        xf.transform_pixels(px, &mut out);
        out
    }

    /// Linear Rec.2020 colours inside `space`'s gamut, from a fixed seed.
    fn working_colours(space: OutputSpace, n: usize) -> Vec<[f32; 3]> {
        let to_export = space.from_rec2020();
        let mut rng = halid_core::synth::SplitMix64(9);
        let mut out = Vec::with_capacity(n);
        while out.len() < n {
            let lin = [rng.next_f32(), rng.next_f32(), rng.next_f32()];
            if mat_vec(&to_export, lin.map(|v| v as f64))
                .iter()
                .all(|v| (0.0..=1.0).contains(v))
            {
                out.push(lin);
            }
        }
        out
    }

    /// A 16-bit file, read back and decoded through the profile it embeds,
    /// is the working-space render it was written from (FR-EXP-02).
    #[test]
    fn a_16_bit_tiff_means_what_its_profile_says() {
        let dir = tempfile::tempdir().unwrap();
        let working = crate::icc::linear_rec2020().unwrap();
        for space in OutputSpace::ALL {
            // Colour: stage 10, as an export runs it.
            let colours = working_colours(space, 2048);
            let xf = OutputTransform::color(&ColorParams::default(), space);
            let samples: Vec<u16> = colours
                .iter()
                .flat_map(|&c| xf.apply_rgb(c).map(quantize_u16))
                .collect();
            let layout = Layout {
                width: 64,
                height: 32,
                channels: Channels::Rgb,
            };
            let p = dir.path().join(format!("{space:?}.tif"));
            write_tiff16(
                &p,
                layout,
                &samples,
                Some(&crate::icc::icc_bytes(space, Channels::Rgb).unwrap()),
                TiffCompression::Deflate,
                Overwrite::Refuse,
            )
            .unwrap();
            let back = read_tiff16(&p).unwrap();
            let embedded = Profile::new_icc(back.icc.as_deref().unwrap()).unwrap();
            let px: Vec<[u16; 3]> = back.samples.as_chunks::<3>().0.to_vec();
            let got = to_lab(&embedded, PixelFormat::RGB_16, &px);
            let want = to_lab(&working, PixelFormat::RGB_FLT, &colours);
            let worst = got
                .iter()
                .zip(&want)
                .map(|(a, b)| delta_e_2000(*a, *b))
                .fold(0f64, f64::max);
            assert!(worst <= 0.5, "{space:?} RGB: max ΔE2000 {worst:.3}");

            // Grey: a B&W frame's linear positive, encoded on the space's curve.
            let levels: Vec<f32> = (0..2048).map(|i| i as f32 / 2047.0).collect();
            let grey: Vec<u16> = levels
                .iter()
                .map(|&v| quantize_u16(OutputTransform::mono(space).apply_mono(v)))
                .collect();
            let layout = Layout {
                width: 64,
                height: 32,
                channels: Channels::Grey,
            };
            let p = dir.path().join(format!("{space:?}-grey.tif"));
            write_tiff16(
                &p,
                layout,
                &grey,
                Some(&crate::icc::icc_bytes(space, Channels::Grey).unwrap()),
                TiffCompression::Deflate,
                Overwrite::Refuse,
            )
            .unwrap();
            let back = read_tiff16(&p).unwrap();
            assert_eq!(back.layout.channels, Channels::Grey);
            let embedded = Profile::new_icc(back.icc.as_deref().unwrap()).unwrap();
            let got = to_lab(&embedded, PixelFormat::GRAY_16, &back.samples);
            let want = to_lab(
                &crate::icc::linear_grey(space).unwrap(),
                PixelFormat::GRAY_FLT,
                &levels,
            );
            let worst = got
                .iter()
                .zip(&want)
                .map(|(a, b)| delta_e_2000(*a, *b))
                .fold(0f64, f64::max);
            assert!(worst <= 0.5, "{space:?} grey: max ΔE2000 {worst:.3}");
        }
    }

    /// An 8-bit JPEG at quality 100, decoded through its profile: flat
    /// patches keep their colour (FR-EXP-02).
    #[test]
    fn a_jpeg_means_what_its_profile_says() {
        const PATCH: u32 = 16;
        let working = crate::icc::linear_rec2020().unwrap();
        for space in OutputSpace::ALL {
            let colours = working_colours(space, 64);
            let xf = OutputTransform::color(&ColorParams::default(), space);
            let layout = Layout {
                width: 8 * PATCH,
                height: 8 * PATCH,
                channels: Channels::Rgb,
            };
            let mut rgb = vec![0u8; layout.samples()];
            for y in 0..layout.height {
                for x in 0..layout.width {
                    let c = xf.apply_rgb(colours[((y / PATCH) * 8 + x / PATCH) as usize]);
                    let i = ((y * layout.width + x) * 3) as usize;
                    for k in 0..3 {
                        rgb[i + k] = (c[k] * 255.0).round() as u8;
                    }
                }
            }
            let jpeg = encode_jpeg(
                layout,
                &rgb,
                100,
                &Embedded::icc(&crate::icc::icc_bytes(space, Channels::Rgb).unwrap()),
            )
            .unwrap();
            let decoded = image::load_from_memory(&jpeg).unwrap().to_rgb8();
            let embedded =
                Profile::new_icc(&crate::icc::icc_bytes(space, Channels::Rgb).unwrap()).unwrap();
            // Each patch's centre pixel.
            let px: Vec<[u8; 3]> = (0..64u32)
                .map(|k| {
                    decoded
                        .get_pixel((k % 8) * PATCH + PATCH / 2, (k / 8) * PATCH + PATCH / 2)
                        .0
                })
                .collect();
            let got = to_lab(&embedded, PixelFormat::RGB_8, &px);
            let want = to_lab(&working, PixelFormat::RGB_FLT, &colours);
            let mean = got
                .iter()
                .zip(&want)
                .map(|(a, b)| delta_e_2000(*a, *b))
                .sum::<f64>()
                / 64.0;
            assert!(mean <= 1.0, "{space:?}: mean ΔE2000 {mean:.3}");
        }
    }
}
