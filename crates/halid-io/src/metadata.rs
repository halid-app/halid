//! An export's ICC, EXIF and XMP, inside the file (FR-EXP-02, -07).

use std::io::{self, Cursor, Seek, Write};

use halid_core::model::{Format, Fraction, Process, RollMeta, ScanExif};
use tiff::encoder::{Rational, TiffEncoder};
use tiff::tags::{Tag, Type};
use tiff::TiffResult;

use crate::image_io::{to_io, Ifd};

/// The `Software` tag, and XMP's `CreatorTool`.
pub(crate) const SOFTWARE: &str = concat!("Halid ", env!("CARGO_PKG_VERSION"));

/// Fixed once files carry it.
pub const XMP_NAMESPACE: &str = "https://github.com/halid-app/halid/xmp/1.0/";

#[derive(Clone, Copy, Debug, Default)]
pub struct Embedded<'a> {
    pub icc: Option<&'a [u8]>,
    /// From the frame's RAW file.
    pub exif: Option<&'a ScanExif>,
    /// As [`xmp`] writes it.
    pub xmp: Option<&'a str>,
}

impl<'a> Embedded<'a> {
    /// Previews and thumbnails.
    pub const NONE: Self = Self {
        icc: None,
        exif: None,
        xmp: None,
    };

    pub fn icc(icc: &'a [u8]) -> Self {
        Self {
            icc: Some(icc),
            ..Self::NONE
        }
    }
}

/// The EXIF tags Halid writes that the `tiff` crate has no name for.
pub(crate) mod tags {
    pub const EXPOSURE_TIME: u16 = 0x829a;
    pub const F_NUMBER: u16 = 0x829d;
    /// `PhotographicSensitivity`, ISO speed.
    pub const ISO: u16 = 0x8827;
    pub const DATE_TIME_ORIGINAL: u16 = 0x9003;
    pub const DATE_TIME_DIGITIZED: u16 = 0x9004;
    pub const OFFSET_TIME_ORIGINAL: u16 = 0x9011;
    pub const OFFSET_TIME_DIGITIZED: u16 = 0x9012;
    pub const FOCAL_LENGTH: u16 = 0x920a;
    pub const LENS_MAKE: u16 = 0xa433;
    pub const LENS_MODEL: u16 = 0xa434;
    /// XMP in a TIFF (XMP Specification Part 3, 1.1.4).
    pub const XMP: u16 = 700;
}

const EXIF_VERSION: &[u8; 4] = b"0232";

pub(crate) fn tag(n: u16) -> Tag {
    Tag::from_u16_exhaustive(n)
}

/// Left out when empty, or not ASCII, which EXIF's ASCII type can't hold.
fn ascii<W: Write + Seek>(dir: &mut Ifd<'_, W>, tag: Tag, text: &str) -> TiffResult<()> {
    let text = text.trim();
    if text.is_empty() || !text.is_ascii() || text.contains('\0') {
        return Ok(());
    }
    dir.write_tag(tag, text)
}

fn rational(f: Fraction) -> Rational {
    Rational { n: f.num, d: f.den }
}

pub(crate) fn write_camera<W: Write + Seek>(
    dir: &mut Ifd<'_, W>,
    exif: &ScanExif,
) -> TiffResult<()> {
    ascii(dir, Tag::Make, &exif.make)?;
    ascii(dir, Tag::Model, &exif.model)
}

/// Apart from the main IFD, which points to it at the returned offset.
pub(crate) fn write_exif_ifd<W: Write + Seek>(
    enc: &mut TiffEncoder<W>,
    exif: &ScanExif,
) -> TiffResult<u32> {
    let mut dir = Ifd::extra(enc)?;
    dir.write_bytes(Tag::ExifVersion, Type::UNDEFINED, EXIF_VERSION)?;
    for (n, value) in [
        (tags::EXPOSURE_TIME, exif.exposure_time),
        (tags::F_NUMBER, exif.f_number),
        (tags::FOCAL_LENGTH, exif.focal_length),
    ] {
        if let Some(value) = value.filter(|f| f.den != 0) {
            dir.write_tag(tag(n), rational(value))?;
        }
    }
    if let Some(iso) = exif.iso {
        dir.write_tag(tag(tags::ISO), iso)?;
    }
    if let Some(scanned) = exif.scanned {
        // Scanned is when the original was made and when it was digitized.
        let at = scanned.to_exif();
        ascii(&mut dir, tag(tags::DATE_TIME_ORIGINAL), &at)?;
        ascii(&mut dir, tag(tags::DATE_TIME_DIGITIZED), &at)?;
        if let Some(offset) = &exif.offset {
            ascii(&mut dir, tag(tags::OFFSET_TIME_ORIGINAL), offset)?;
            ascii(&mut dir, tag(tags::OFFSET_TIME_DIGITIZED), offset)?;
        }
    }
    ascii(
        &mut dir,
        tag(tags::LENS_MAKE),
        exif.lens_make.as_deref().unwrap_or_default(),
    )?;
    ascii(
        &mut dir,
        tag(tags::LENS_MODEL),
        exif.lens_model.as_deref().unwrap_or_default(),
    )?;
    dir.finish()
}

pub(crate) fn write_xmp<W: Write + Seek>(dir: &mut Ifd<'_, W>, xmp: &str) -> TiffResult<()> {
    dir.write_bytes(tag(tags::XMP), Type::BYTE, xmp.as_bytes())
}

/// A TIFF structure: the camera's IFD pointing to the EXIF IFD, offsets from its start.
pub(crate) fn exif_block(exif: &ScanExif) -> io::Result<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    let mut enc = TiffEncoder::new(&mut out).map_err(to_io)?;
    let pointer = write_exif_ifd(&mut enc, exif).map_err(to_io)?;
    let mut ifd0 = Ifd::image(&mut enc).map_err(to_io)?;
    write_camera(&mut ifd0, exif).map_err(to_io)?;
    ifd0.write_tag(Tag::Software, SOFTWARE).map_err(to_io)?;
    ifd0.write_tag(Tag::ExifDirectory, pointer).map_err(to_io)?;
    ifd0.finish().map_err(to_io)?;
    Ok(out.into_inner())
}

/// The namespace a JPEG's XMP APP1 segment starts with.
pub(crate) const XMP_JPEG_HEADER: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

/// The stock is a keyword too; details the roll doesn't have are left out.
pub fn xmp(roll: &RollMeta, frame: u32) -> String {
    let mut props = String::new();
    let mut prop = |name: &str, value: &str| {
        let value = escape(value.trim());
        if !value.trim().is_empty() {
            props.push_str(&format!("   <halid:{name}>{value}</halid:{name}>\n"));
        }
    };
    prop("roll", &roll.name);
    prop("frame", &frame.to_string());
    if let Some(stock) = &roll.stock {
        prop("stock", &stock.name);
        prop("process", process(stock.process));
        prop(
            "iso",
            &stock.iso.map(|iso| iso.to_string()).unwrap_or_default(),
        );
    }
    prop("format", format(roll.format));
    prop(
        "shotStart",
        &roll.shot.start.map(|d| d.to_string()).unwrap_or_default(),
    );
    prop(
        "shotEnd",
        &roll.shot.end.map(|d| d.to_string()).unwrap_or_default(),
    );
    prop("camera", &roll.camera);
    prop("lens", &roll.lens);
    prop("notes", &roll.notes);
    let keywords = match roll.stock.as_ref().map(|s| s.name.trim()).filter(|s| !s.is_empty()) {
        Some(stock) => format!("   <dc:subject>\n    <rdf:Bag>\n     <rdf:li>{}</rdf:li>\n    </rdf:Bag>\n   </dc:subject>\n", escape(stock)),
        None => String::new(),
    };
    format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n \
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  \
         <rdf:Description rdf:about=\"\"\n    \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n    \
         xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"\n    \
         xmlns:halid=\"{XMP_NAMESPACE}\">\n   \
         <xmp:CreatorTool>{SOFTWARE}</xmp:CreatorTool>\n\
         {keywords}{props}  \
         </rdf:Description>\n \
         </rdf:RDF>\n\
         </x:xmpmeta>\n\
         <?xpacket end=\"w\"?>"
    )
}

fn process(p: Process) -> &'static str {
    match p {
        Process::C41 => "C-41",
        Process::Bw => "B&W",
        Process::E6 => "E-6",
        Process::Ecn2 => "ECN-2",
    }
}

/// As the roll's format is stored; an unnamed one is left out.
fn format(f: Format) -> &'static str {
    match f {
        Format::Mm35 => "35mm",
        Format::HalfFrame => "half-frame",
        Format::M645 => "6x4.5",
        Format::M66 => "6x6",
        Format::M67 => "6x7",
        Format::M69 => "6x9",
        Format::Other(_) => "",
    }
}

/// As XML content: markup escaped, the control characters XML can't hold left out.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use halid_core::model::{Date, RollId, ShotDates, Stock};
    use std::collections::BTreeMap;

    /// A frame's EXIF, as a Panasonic scan's.
    pub(crate) fn scan_exif() -> ScanExif {
        ScanExif {
            make: "Panasonic".into(),
            model: "DC-G9".into(),
            lens_make: Some("OLYMPUS".into()),
            lens_model: Some("OLYMPUS M.60mm F2.8 Macro".into()),
            exposure_time: Some(Fraction { num: 1, den: 160 }),
            f_number: Some(Fraction { num: 56, den: 10 }),
            iso: Some(200),
            focal_length: Some(Fraction { num: 60, den: 1 }),
            scanned: "2026-10-12T21:04:09".parse().ok(),
            offset: Some("+02:00".into()),
        }
    }

    /// A roll with every detail.
    pub(crate) fn roll() -> RollMeta {
        let mut roll = RollMeta::new(RollId::from("r1"), "Portra 400 · Aug 2026");
        roll.stock = Some(Stock::custom("Kodak Portra 400", Process::C41, Some(400)));
        roll.shot = ShotDates::new(Date::new(2026, 8, 1), Date::new(2026, 8, 20));
        roll.camera = "Nikon FM2".into();
        roll.lens = "Nikkor 50mm f/1.4".into();
        roll.notes = "Rain & <fog>\nat the coast".into();
        roll
    }

    /// A tag's type, count and value bytes.
    pub(crate) type Field = (u16, u32, Vec<u8>);

    /// By type, BYTE (1) to DOUBLE (12).
    const TYPE_BYTES: [usize; 13] = [0, 1, 1, 2, 4, 8, 1, 1, 2, 4, 8, 4, 8];

    /// The fields of the little-endian IFD at `at` in a TIFF structure.
    pub(crate) fn ifd(tiff: &[u8], at: usize) -> BTreeMap<u16, Field> {
        let u16_at = |i: usize| u16::from_le_bytes([tiff[i], tiff[i + 1]]);
        let u32_at = |i: usize| u32::from_le_bytes(tiff[i..i + 4].try_into().unwrap());
        (0..u16_at(at) as usize)
            .map(|k| {
                let e = at + 2 + k * 12;
                let (ty, count) = (u16_at(e + 2), u32_at(e + 4));
                let size = TYPE_BYTES[ty as usize] * count as usize;
                let data = if size <= 4 {
                    tiff[e + 8..e + 8 + size].to_vec()
                } else {
                    tiff[u32_at(e + 8) as usize..][..size].to_vec()
                };
                (u16_at(e), (ty, count, data))
            })
            .collect()
    }

    pub(crate) fn first_ifd(tiff: &[u8]) -> usize {
        assert_eq!(&tiff[..4], b"II*\0");
        u32::from_le_bytes(tiff[4..8].try_into().unwrap()) as usize
    }

    /// TIFF 6.0: every IFD, and every value outside its entry, starts on a word boundary.
    pub(crate) fn assert_word_aligned(tiff: &[u8]) {
        let u16_at = |i: usize| u16::from_le_bytes([tiff[i], tiff[i + 1]]);
        let u32_at = |i: usize| u32::from_le_bytes(tiff[i..i + 4].try_into().unwrap()) as usize;
        let mut ifds = vec![first_ifd(tiff)];
        while let Some(at) = ifds.pop() {
            assert_eq!(at % 2, 0, "the IFD at {at}");
            let n = u16_at(at) as usize;
            for e in (0..n).map(|k| at + 2 + k * 12) {
                let (tag, count) = (u16_at(e), u32_at(e + 4));
                let size = TYPE_BYTES[u16_at(e + 2) as usize] * count;
                let values = if size <= 4 { e + 8 } else { u32_at(e + 8) };
                assert!(
                    size <= 4 || values % 2 == 0,
                    "tag {tag}'s value at {values}"
                );
                // SubIFDs, ExifDirectory.
                if matches!(tag, 330 | 0x8769) {
                    ifds.extend((0..count).map(|i| u32_at(values + 4 * i)));
                }
            }
            ifds.extend(Some(u32_at(at + 2 + n * 12)).filter(|&next| next != 0));
        }
    }

    pub(crate) fn ascii_of(f: &Field) -> &str {
        assert_eq!(f.0, 2, "ASCII");
        std::str::from_utf8(f.2.strip_suffix(b"\0").expect("NUL-terminated")).unwrap()
    }

    pub(crate) fn rational_of(f: &Field) -> (u32, u32) {
        assert_eq!((f.0, f.1), (5, 1), "one RATIONAL");
        (
            u32::from_le_bytes(f.2[..4].try_into().unwrap()),
            u32::from_le_bytes(f.2[4..].try_into().unwrap()),
        )
    }

    /// The camera in the main IFD, the rest in the EXIF IFD it points to.
    pub(crate) fn check_exif(tiff: &[u8], ifd0: &BTreeMap<u16, Field>) {
        assert_eq!(ascii_of(&ifd0[&271]), "Panasonic");
        assert_eq!(ascii_of(&ifd0[&272]), "DC-G9");
        assert_eq!(ifd0[&0x8769].0, 4, "ExifDirectory is a LONG");
        let exif = ifd(
            tiff,
            u32::from_le_bytes(ifd0[&0x8769].2[..4].try_into().unwrap()) as usize,
        );
        assert_eq!(exif[&0x9000], (7, 4, b"0232".to_vec()), "ExifVersion");
        assert_eq!(
            ascii_of(&exif[&0x9003]),
            "2026:10:12 21:04:09",
            "DateTimeOriginal: the scan"
        );
        assert_eq!(
            ascii_of(&exif[&0x9004]),
            "2026:10:12 21:04:09",
            "DateTimeDigitized"
        );
        assert_eq!(ascii_of(&exif[&0x9011]), "+02:00");
        assert_eq!(rational_of(&exif[&0x829a]), (1, 160));
        assert_eq!(rational_of(&exif[&0x829d]), (56, 10));
        assert_eq!(rational_of(&exif[&0x920a]), (60, 1));
        assert_eq!(exif[&0x8827], (3, 1, 200u16.to_le_bytes().to_vec()), "ISO");
        assert_eq!(ascii_of(&exif[&0xa433]), "OLYMPUS");
        assert_eq!(ascii_of(&exif[&0xa434]), "OLYMPUS M.60mm F2.8 Macro");
        let ordered: Vec<u16> = exif.keys().copied().collect();
        assert!(ordered.is_sorted(), "tags ascend");
    }

    #[test]
    fn a_jpeg_exif_block_is_the_camera_and_its_exif_ifd() {
        let block = exif_block(&scan_exif()).unwrap();
        let ifd0 = ifd(&block, first_ifd(&block));
        check_exif(&block, &ifd0);
        assert_eq!(ascii_of(&ifd0[&305]), SOFTWARE);
    }

    #[test]
    fn a_jpeg_exif_blocks_ifds_and_values_start_on_a_word_boundary() {
        // Makes of both lengths' parity.
        for make in ["Panasonic", "Sony"] {
            let exif = ScanExif {
                make: make.into(),
                ..scan_exif()
            };
            assert_word_aligned(&exif_block(&exif).unwrap());
        }
    }

    #[test]
    fn what_the_raw_file_lacks_is_left_out() {
        let bare = ScanExif {
            make: "Ünïcode".into(),
            model: "Z 6II".into(),
            ..ScanExif::default()
        };
        let block = exif_block(&bare).unwrap();
        let ifd0 = ifd(&block, first_ifd(&block));
        assert!(!ifd0.contains_key(&271), "a make that isn't ASCII");
        assert_eq!(ascii_of(&ifd0[&272]), "Z 6II");
        let exif = ifd(
            &block,
            u32::from_le_bytes(ifd0[&0x8769].2[..4].try_into().unwrap()) as usize,
        );
        assert_eq!(
            exif.keys().copied().collect::<Vec<_>>(),
            [0x9000],
            "only the version"
        );
    }

    #[test]
    fn the_xmp_holds_the_roll_with_the_stock_as_a_keyword() {
        let packet = xmp(&roll(), 12);
        assert!(
            packet.starts_with("<?xpacket begin=\"\u{feff}\"")
                && packet.ends_with("<?xpacket end=\"w\"?>")
        );
        for line in [
            &format!("xmlns:halid=\"{XMP_NAMESPACE}\""),
            "<dc:subject>\n    <rdf:Bag>\n     <rdf:li>Kodak Portra 400</rdf:li>",
            "<halid:roll>Portra 400 · Aug 2026</halid:roll>",
            "<halid:frame>12</halid:frame>",
            "<halid:stock>Kodak Portra 400</halid:stock>",
            "<halid:process>C-41</halid:process>",
            "<halid:iso>400</halid:iso>",
            "<halid:format>35mm</halid:format>",
            "<halid:shotStart>2026-08-01</halid:shotStart>",
            "<halid:shotEnd>2026-08-20</halid:shotEnd>",
            "<halid:camera>Nikon FM2</halid:camera>",
            "<halid:lens>Nikkor 50mm f/1.4</halid:lens>",
            "<halid:notes>Rain &amp; &lt;fog&gt;\nat the coast</halid:notes>",
            &format!("<xmp:CreatorTool>{SOFTWARE}</xmp:CreatorTool>"),
        ] {
            assert!(packet.contains(line), "{line} in\n{packet}");
        }
        assert!(
            !packet.contains("Exif") && !packet.contains("DateCreated"),
            "the scan's date is EXIF's alone"
        );
    }

    #[test]
    fn a_roll_with_few_details_writes_only_those() {
        let mut roll = RollMeta::new(RollId::from("r2"), "Roll");
        roll.format = Format::Other(5);
        roll.notes = "\u{7}".into();
        let packet = xmp(&roll, 1);
        let props: Vec<&str> = packet
            .lines()
            .filter(|l| l.trim_start().starts_with("<halid:"))
            .map(str::trim)
            .collect();
        assert_eq!(
            props,
            [
                "<halid:roll>Roll</halid:roll>",
                "<halid:frame>1</halid:frame>"
            ]
        );
        assert!(!packet.contains("dc:subject"), "no stock, no keyword");
    }
}
