//! `halid-raw`: RAW decoding to linear camera-native RGB (SPEC §8 stage 1).
//!
//! ```text
//! I_c = demosaic(raw − black) / (white − black)     unity white balance
//! ```
//!
//! Decoding uses [`rawler`] (pure Rust, LGPL-2.1). No camera tone curve and
//! no as-shot white balance are applied: stage 4 divides by the film base,
//! which cancels any per-channel gain (§8 note 1).
//!
//! * **Proxies** ([`Resolution::Proxy`]) use an n×n superpixel reduction:
//!   2×2 for Bayer, 3×3 for X-Trans. Each output pixel averages the samples
//!   of each colour inside its block.
//! * **Full resolution** ([`Resolution::Full`]) uses rawler's PPG demosaic
//!   for Bayer and its Markesteijn demosaic for X-Trans.
//!
//! Proxy and full-resolution images cover exactly the same sensor area, so
//! geometry in full-resolution pixels maps onto a proxy by `scale = 1/n`.
//! Pixels whose RAW value reaches [`DecodeOptions::clip_threshold`] of the
//! white level are flagged in the clip mask.
//!
//! SPEC: the spec does not mention the RAW orientation tag. It is ignored
//! (rawler does not apply it either): frames stay in sensor orientation, and
//! turning them is the operator's `rotate90` / `flip` (FR-GEO-03). This also
//! keeps a flat-field in the same orientation as the roll.

use std::path::Path;

use halid_core::color::{self, Mat3};
use halid_core::{LinearFrame, Mask, RgbImage};
use rawler::cfa::CFA;
use rawler::imgop::sensor::bayer::ppg::PPGDemosaic;
use rawler::imgop::sensor::xtrans::markesteijn::XTransMarkesteijnDemosaic;
use rawler::imgop::sensor::{Demosaic, SensorType};
use rawler::imgop::xyz::Illuminant;
use rawler::imgop::{Dim2, Point, Rect};
use rawler::pixarray::PixF32;
use rawler::rawimage::{CFAConfig, RawImage, RawImageData, RawPhotometricInterpretation};

#[derive(Debug, thiserror::Error)]
pub enum RawError {
    /// The file couldn't be read: it isn't there, say, may not be read, or
    /// its share dropped part-way.
    #[error("could not read {path}: {error}")]
    Io { path: String, error: std::io::Error },
    #[error("rawler could not decode {path}: {message}")]
    Decode { path: String, message: String },
    #[error("unsupported RAW layout in {path}: {what}")]
    Unsupported { path: String, what: String },
}

pub type Result<T> = std::result::Result<T, RawError>;

/// Sensor layout of a decoded RAW.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sensor {
    Bayer,
    XTrans,
    /// Already demosaiced linear RGB (e.g. linear DNG).
    LinearRgb,
}

impl Sensor {
    /// Superpixel size for proxies.
    pub fn block(self) -> usize {
        match self {
            Sensor::Bayer | Sensor::LinearRgb => 2,
            Sensor::XTrans => 3,
        }
    }
}

/// Metadata of a decoded RAW.
#[derive(Clone, Debug, PartialEq)]
pub struct RawInfo {
    pub make: String,
    pub model: String,
    pub sensor: Sensor,
    /// CFA pattern name as reported by rawler (e.g. `RGGB`, 36 letters for
    /// X-Trans).
    pub cfa: String,
    /// Full-resolution size of the decoded image (after the default crop).
    pub width: usize,
    pub height: usize,
    pub bits_per_sample: usize,
    pub black_levels: Vec<f32>,
    pub white_levels: Vec<f32>,
    /// XYZ→camera matrix (DNG `ColorMatrix` convention), preferring the D65
    /// calibration.
    pub xyz_to_cam: Option<Mat3>,
    pub matrix_illuminant: Option<String>,
    /// How it was exposed, when its EXIF records the time at least: each
    /// frame's base follows it (FR-CONV-02).
    pub exposure: Option<halid_core::model::Exposure>,
    /// Anything worth telling the user (missing matrix, etc.).
    pub notes: Vec<String>,
}

impl RawInfo {
    /// Stage-9 camera matrix `M_cam→2020`, or identity (with a note) when
    /// the file has no usable colour matrix.
    pub fn cam_to_rec2020(&self) -> Mat3 {
        self.xyz_to_cam
            .as_ref()
            .and_then(color::camera_to_rec2020)
            .unwrap_or(color::IDENTITY)
    }

    /// Camera-RGB luminance weights for the B&W path.
    pub fn luma_weights(&self) -> [f32; 3] {
        color::camera_luma_weights(&self.cam_to_rec2020())
    }

    pub fn source_info(&self) -> halid_core::SourceInfo {
        halid_core::SourceInfo {
            make: self.make.clone(),
            model: self.model.clone(),
            width: self.width,
            height: self.height,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// Superpixel proxy (1/2 or 1/3 linear size).
    Proxy,
    /// Full resolution, demosaiced.
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecodeOptions {
    pub resolution: Resolution,
    /// Normalised RAW value at or above which a sample counts as clipped.
    ///
    /// SPEC: §8 note 1 asks to flag pixels that clip in the RAW but gives no
    /// threshold. 0.98 of the white level allows for sensors that saturate
    /// slightly below their nominal white level.
    pub clip_threshold: f32,
    /// Markesteijn passes for X-Trans (1 or 3).
    pub xtrans_passes: usize,
}

impl Default for DecodeOptions {
    fn default() -> Self {
        Self {
            resolution: Resolution::Proxy,
            clip_threshold: 0.98,
            xtrans_passes: 1,
        }
    }
}

impl DecodeOptions {
    pub fn proxy() -> Self {
        Self::default()
    }

    pub fn full() -> Self {
        Self {
            resolution: Resolution::Full,
            ..Self::default()
        }
    }
}

/// A decoded frame: stage-1 output plus metadata.
#[derive(Clone, Debug)]
pub struct Decoded {
    pub frame: LinearFrame,
    pub info: RawInfo,
}

/// Decode a RAW file (stage 1).
pub fn decode_file(path: &Path, opts: &DecodeOptions) -> Result<Decoded> {
    let (raw, exposure) = load(path)?;
    // rawler's demosaics can panic too.
    guarded(path, || Ok(decode(path, raw, exposure, opts)))?
}

/// Decode only far enough to read metadata. (rawler decodes the image data
/// too; there is no cheaper metadata-only path for every format.)
pub fn probe_file(path: &Path) -> Result<RawInfo> {
    let (raw, exposure) = load(path)?;
    Ok(info(&raw, &Layout::of(path, &raw)?, exposure))
}

/// A RAW file's embedded preview: the camera's own JPEG, 8-bit RGB.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

/// The embedded preview, at most `max_long_edge` pixels on its long edge
/// (FR-IMP-03: what shows before a frame is converted). `None` when the
/// file has none. It is the negative, as the camera saw it.
pub fn embedded_preview(path: &Path, max_long_edge: u32) -> Result<Option<Preview>> {
    let image = with_decoder(path, |source, decoder, params| {
        match decoder.preview_image(source, params)? {
            Some(image) => Ok(Some(image)),
            None => decoder.thumbnail_image(source, params),
        }
    })?;
    Ok(image.map(|image| preview(image, max_long_edge)))
}

/// What a folder listing needs from a RAW file (FR-IMP-02), read without
/// decoding its image data.
#[derive(Clone, Debug, PartialEq)]
pub struct Glance {
    /// The camera, as "Nikon Z 6II".
    pub camera: Option<String>,
    /// EXIF `DateTimeOriginal`: when the frame was scanned.
    pub captured: Option<halid_core::model::DateTime>,
    /// How it was exposed, when its EXIF records the time at least.
    pub exposure: Option<halid_core::model::Exposure>,
    /// The smallest embedded image, at most [`GLANCE_LONG_EDGE`] pixels on
    /// its long edge. `None` when the file has none.
    pub thumbnail: Option<Preview>,
}

pub const GLANCE_LONG_EDGE: u32 = 256;

/// A RAW file at a glance: its camera, capture time, exposure and embedded
/// thumbnail.
pub fn glance(path: &Path) -> Result<Glance> {
    with_decoder(path, |source, decoder, params| {
        let meta = decoder.raw_metadata(source, params)?;
        let image = match decoder.thumbnail_image(source, params)? {
            Some(image) => Some(image),
            None => decoder.preview_image(source, params)?,
        };
        let (make, model) = (meta.make.trim(), meta.model.trim());
        let camera = match (make, model) {
            ("", "") => None,
            (make, model)
                if make.is_empty() || model.to_lowercase().starts_with(&make.to_lowercase()) =>
            {
                Some(model.to_owned())
            }
            (make, "") => Some(make.to_owned()),
            (make, model) => Some(format!("{make} {model}")),
        };
        let captured = meta
            .exif
            .date_time_original
            .as_deref()
            .and_then(halid_core::model::DateTime::from_exif);
        let exposure = exposure_of(&meta.exif);
        Ok(Glance {
            camera,
            captured,
            exposure,
            thumbnail: image.map(|i| preview(i, GLANCE_LONG_EDGE)),
        })
    })
}

/// A RAW file's EXIF `DateTimeOriginal`, read from its metadata alone: what
/// tells it apart once it's renamed (FR-DATA-07).
pub fn captured(path: &Path) -> Result<Option<halid_core::model::DateTime>> {
    with_decoder(path, |source, decoder, params| {
        let meta = decoder.raw_metadata(source, params)?;
        Ok(meta
            .exif
            .date_time_original
            .as_deref()
            .and_then(halid_core::model::DateTime::from_exif))
    })
}

/// What an export copies into its EXIF (FR-EXP-07), read from the RAW
/// file's metadata alone.
pub fn scan_exif(path: &Path) -> Result<halid_core::model::ScanExif> {
    with_decoder(path, |source, decoder, params| {
        Ok(scan_exif_of(decoder.raw_metadata(source, params)?))
    })
}

/// The scanning camera, its lens and the scan's exposure. The lens is the
/// one the camera recorded, else the one rawler knows from its ID.
fn scan_exif_of(meta: rawler::decoders::RawMetadata) -> halid_core::model::ScanExif {
    use halid_core::model::{DateTime, Fraction, ScanExif};
    let fraction =
        |r: rawler::formats::tiff::Rational| (r.d != 0).then_some(Fraction { num: r.n, den: r.d });
    let text = |s: Option<String>| {
        s.map(|s| {
            s.trim_matches(|c: char| c == '\0' || c.is_whitespace())
                .to_owned()
        })
        .filter(|s| !s.is_empty())
    };
    let e = meta.exif;
    ScanExif {
        lens_make: text(e.lens_make)
            .or_else(|| text(meta.lens.as_ref().map(|l| l.lens_make.clone()))),
        lens_model: text(e.lens_model).or_else(|| text(meta.lens.map(|l| l.lens_model))),
        exposure_time: e.exposure_time.and_then(fraction),
        f_number: e.fnumber.and_then(fraction),
        iso: e
            .iso_speed_ratings
            .or_else(|| e.iso_speed.and_then(|v| u16::try_from(v).ok())),
        focal_length: e.focal_length.and_then(fraction),
        scanned: e
            .date_time_original
            .as_deref()
            .and_then(DateTime::from_exif),
        offset: text(e.offset_time_original),
        make: meta.make,
        model: meta.model,
    }
}

/// A capture's exposure from its EXIF: none without a time. A rational
/// over 0, or a value of 0, isn't one.
fn exposure_of(e: &rawler::exif::Exif) -> Option<halid_core::model::Exposure> {
    let value = |r: rawler::formats::tiff::Rational| {
        (r.n != 0 && r.d != 0).then(|| r.n as f32 / r.d as f32)
    };
    let iso = e
        .iso_speed_ratings
        .map(u32::from)
        .or(e.iso_speed)
        .filter(|&iso| iso != 0);
    Some(halid_core::model::Exposure {
        time: e.exposure_time.and_then(value)?,
        aperture: e.fnumber.and_then(value),
        iso,
    })
}

/// Run `f` on a RAW file's decoder, its panics reported as decode errors.
fn with_decoder<T: Send + 'static>(
    path: &Path,
    f: impl FnOnce(
            &rawler::rawsource::RawSource,
            &dyn rawler::decoders::Decoder,
            &rawler::decoders::RawDecodeParams,
        ) -> rawler::Result<T>
        + std::panic::UnwindSafe
        + Send
        + 'static,
) -> Result<T> {
    let source = open(path)?;
    guarded(path, move || {
        let decoder = rawler::get_decoder(&source).map_err(|e| e.to_string())?;
        let params = rawler::decoders::RawDecodeParams::default();
        f(&source, decoder.as_ref(), &params).map_err(|e| e.to_string())
    })
}

/// Run rawler on a RAW file, its errors and its panics reported as the
/// file's decode errors: rawler panics on some malformed or unimplemented
/// inputs, which mustn't take the whole batch down.
fn guarded<T>(
    path: &Path,
    f: impl FnOnce() -> std::result::Result<T, String> + std::panic::UnwindSafe,
) -> Result<T> {
    let decode_error = |message: String| RawError::Decode {
        path: path.display().to_string(),
        message,
    };
    std::panic::catch_unwind(f)
        .map_err(|panic| decode_error(panic_message(panic)))?
        .map_err(decode_error)
}

fn preview(image: image::DynamicImage, max_long_edge: u32) -> Preview {
    let small = if image.width().max(image.height()) > max_long_edge {
        image.thumbnail(max_long_edge, max_long_edge)
    } else {
        image
    };
    let rgb = small.to_rgb8();
    Preview {
        width: rgb.width() as usize,
        height: rgb.height() as usize,
        rgb: rgb.into_raw(),
    }
}

/// A RAW file's image, and its exposure from the same read: metadata that
/// can't be read leaves it out, not the image.
fn load(path: &Path) -> Result<(RawImage, Option<halid_core::model::Exposure>)> {
    let source = open(path)?;
    guarded(path, move || {
        let decoder = rawler::get_decoder(&source).map_err(|e| e.to_string())?;
        let params = rawler::decoders::RawDecodeParams::default();
        let raw = decoder
            .raw_image(&source, &params, false)
            .map_err(|e| e.to_string())?;
        let exposure = decoder
            .raw_metadata(&source, &params)
            .ok()
            .and_then(|meta| exposure_of(&meta.exif));
        Ok((raw, exposure))
    })
}

/// A RAW file, read whole for rawler: one that can't be read says why, where
/// rawler would say only that it couldn't decode it. Not memory-mapped, as
/// rawler would: a read that fails under a map (a share that drops, a file
/// cut short) raises SIGBUS and ends the process, where it should fail one
/// frame (NFR-REL-03). rawler asks the kernel to read the whole of a map
/// ahead, so this reads no more.
fn open(path: &Path) -> Result<rawler::rawsource::RawSource> {
    let bytes = std::fs::read(path).map_err(|error| RawError::Io {
        path: path.display().to_string(),
        error,
    })?;
    let source = rawler::rawsource::RawSource::new_from_shared_vec(std::sync::Arc::new(bytes));
    Ok(source.with_path(path))
}

fn panic_message(panic: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = panic.downcast_ref::<&str>() {
        format!("decoder panicked: {s}")
    } else if let Some(s) = panic.downcast_ref::<String>() {
        format!("decoder panicked: {s}")
    } else {
        "decoder panicked".to_string()
    }
}

/// Top-left corner of a DNG's ActiveArea, where DNG anchors both the
/// `CFAPattern` and the `BlackLevel` repeat pattern. `None` for other
/// formats, whose rawler patterns are anchored at the sensor origin.
fn dng_active_origin(raw: &RawImage) -> Option<(usize, usize)> {
    (raw.camera.mode == "dng")
        .then(|| raw.active_area.map(|a| (a.p.x, a.p.y)))
        .flatten()
}

/// The CFA with its pattern anchored at the sensor origin.
///
/// Works around a rawler 0.8.0 bug: for a DNG with an ActiveArea, rawler
/// converts the active-area-relative `CFAPattern` with
/// `cfa.shift(left, top)`, i.e. P(r + top, c + left), where DNG needs
/// P(r − top, c − left) (`decoders/dng.rs`, `get_cfa`). A 2×2 Bayer
/// pattern can't tell the difference, but a 6×6 X-Trans pattern with an
/// offset that isn't a multiple of 6 gets the wrong colours. Shifting
/// rawler's result by −2 × offset gives P(r − top, c − left).
fn sensor_cfa(raw: &RawImage, cfa: &CFA) -> CFA {
    match dng_active_origin(raw) {
        Some((left, top)) => {
            let back = |off: usize, n: usize| (n - (2 * off) % n) % n;
            cfa.shift(back(left, cfa.width), back(top, cfa.height))
        }
        None => cfa.clone(),
    }
}

/// How a RAW holds its colour.
enum Mosaic {
    /// One sample a pixel under a colour filter array, Bayer or X-Trans, its
    /// pattern anchored at the sensor origin ([`sensor_cfa`]).
    Cfa(Box<CFAConfig>),
    /// Three samples a pixel: already demosaiced linear RGB.
    LinearRgb,
}

impl Mosaic {
    fn sensor(&self) -> Sensor {
        match self {
            Mosaic::Cfa(config) => match config.sensor {
                SensorType::Bayer => Sensor::Bayer,
                SensorType::Xtrans => Sensor::XTrans,
            },
            Mosaic::LinearRgb => Sensor::LinearRgb,
        }
    }
}

/// Resolved sensor layout and crop.
struct Layout {
    mosaic: Mosaic,
    /// Crop in RAW pixels, aligned to the superpixel grid and a multiple of
    /// the block size in both dimensions.
    crop: Rect,
}

impl Layout {
    /// A RAW file's layout, or why it isn't supported.
    fn of(path: &Path, raw: &RawImage) -> Result<Layout> {
        Self::resolve(raw).map_err(|what| RawError::Unsupported {
            path: path.display().to_string(),
            what,
        })
    }

    fn resolve(raw: &RawImage) -> std::result::Result<Layout, String> {
        if raw.fuji_rotation_width.is_some() {
            return Err("Fuji SuperCCD (45°-rotated) sensors are not supported".into());
        }
        let mosaic = match &raw.photometric {
            RawPhotometricInterpretation::Cfa(config) => {
                if !config.cfa.is_rgb() {
                    return Err(format!(
                        "CFA pattern {} is not a 3-colour RGB pattern",
                        config.cfa.name
                    ));
                }
                Mosaic::Cfa(Box::new(CFAConfig {
                    cfa: sensor_cfa(raw, &config.cfa),
                    ..config.clone()
                }))
            }
            RawPhotometricInterpretation::LinearRaw if raw.cpp == 3 => Mosaic::LinearRgb,
            RawPhotometricInterpretation::LinearRaw => {
                return Err(format!("linear RAW with {} samples per pixel", raw.cpp))
            }
            RawPhotometricInterpretation::BlackIsZero => {
                return Err("monochrome sensors are not supported".into())
            }
        };
        // A tag the file gives with no values parses, but leaves nothing to
        // scale by.
        if raw.blacklevel.levels.is_empty() || raw.whitelevel.0.is_empty() {
            return Err("no black or white level".into());
        }
        let full = Rect::new(Point::new(0, 0), Dim2::new(raw.width, raw.height));
        let area = raw.crop_area.or(raw.active_area).unwrap_or(full);
        let n = mosaic.sensor().block();
        let (ox, oy) = match &mosaic {
            Mosaic::Cfa(config) if config.sensor == SensorType::Xtrans => xtrans_phase(&config.cfa)
                .ok_or("no 3×3 X-Trans phase with all three colours in every block")?,
            _ => (0, 0),
        };
        // Round the origin up onto the superpixel grid, then trim the size to
        // whole blocks.
        let align = |v: usize, phase: usize| v + (n - (v + n - phase % n) % n) % n;
        let x0 = align(area.p.x, ox);
        let y0 = align(area.p.y, oy);
        let x1 = (area.p.x + area.d.w).min(raw.width);
        let y1 = (area.p.y + area.d.h).min(raw.height);
        if x1 <= x0 + n || y1 <= y0 + n {
            return Err("crop area is empty".into());
        }
        let w = (x1 - x0) / n * n;
        let h = (y1 - y0) / n * n;
        Ok(Layout {
            mosaic,
            crop: Rect::new(Point::new(x0, y0), Dim2::new(w, h)),
        })
    }
}

/// For X-Trans, find the offset (ox, oy) of the 3×3 block grid such that
/// every block of the 6×6 period contains R, G and B, preferring the phase
/// with the most balanced blocks (2 R, 5 G, 2 B with green in the centre).
fn xtrans_phase(cfa: &CFA) -> Option<(usize, usize)> {
    let mut best: Option<((usize, usize), usize)> = None;
    for oy in 0..3 {
        for ox in 0..3 {
            let mut worst = usize::MAX;
            for by in 0..2 {
                for bx in 0..2 {
                    let mut count = [0usize; 3];
                    for dy in 0..3 {
                        for dx in 0..3 {
                            count[cfa.color_at(oy + 3 * by + dy, ox + 3 * bx + dx)] += 1;
                        }
                    }
                    worst = worst.min(*count.iter().min().unwrap());
                }
            }
            if worst > 0 && best.is_none_or(|(_, w)| worst > w) {
                best = Some(((ox, oy), worst));
            }
        }
    }
    best.map(|(p, _)| p)
}

fn info(raw: &RawImage, layout: &Layout, exposure: Option<halid_core::model::Exposure>) -> RawInfo {
    let mut notes = Vec::new();
    let (xyz_to_cam, matrix_illuminant) = match pick_matrix(raw) {
        Some((m, ill)) => (Some(m), Some(ill)),
        None => {
            notes
                .push("no colour matrix in file; using identity for the camera matrix".to_string());
            (None, None)
        }
    };
    if let Some(ill) = &matrix_illuminant {
        if ill != "D65" {
            notes.push(format!("no D65 colour matrix; using the {ill} calibration"));
        }
    }
    RawInfo {
        make: if raw.clean_make.is_empty() {
            raw.make.clone()
        } else {
            raw.clean_make.clone()
        },
        model: if raw.clean_model.is_empty() {
            raw.model.clone()
        } else {
            raw.clean_model.clone()
        },
        sensor: layout.mosaic.sensor(),
        cfa: match &layout.mosaic {
            Mosaic::Cfa(config) => config.cfa.name.clone(),
            Mosaic::LinearRgb => "linear".into(),
        },
        width: layout.crop.d.w,
        height: layout.crop.d.h,
        bits_per_sample: raw.bps,
        black_levels: raw.blacklevel.as_vec(),
        white_levels: raw.whitelevel.as_vec(),
        xyz_to_cam,
        matrix_illuminant,
        exposure,
        notes,
    }
}

/// XYZ→camera matrix, D65 first. SPEC: §8 stage 9 takes "the camera
/// matrix" from the RAW metadata; when only another calibration illuminant
/// is present we use it unadapted (the film dyes are not colorimetric
/// anyway, §8 note 9) and say so.
fn pick_matrix(raw: &RawImage) -> Option<(Mat3, String)> {
    let order = [
        Illuminant::D65,
        Illuminant::D55,
        Illuminant::D50,
        Illuminant::D75,
        Illuminant::Daylight,
        Illuminant::A,
    ];
    let pick = order
        .iter()
        .find_map(|ill| raw.color_matrix.get(ill).map(|m| (m.clone(), *ill)))
        .or_else(|| {
            raw.color_matrix
                .iter()
                .next()
                .map(|(ill, m)| (m.clone(), *ill))
        })?;
    let (m, ill) = pick;
    if m.len() < 9 {
        return None;
    }
    let mat = [
        [m[0] as f64, m[1] as f64, m[2] as f64],
        [m[3] as f64, m[4] as f64, m[5] as f64],
        [m[6] as f64, m[7] as f64, m[8] as f64],
    ];
    if mat.iter().flatten().all(|v| *v == 0.0) {
        return None;
    }
    Some((mat, format!("{ill:?}")))
}

/// Black/white scaling `(raw − black)/(white − black)` and the clip flag,
/// evaluated per sample straight from the RAW buffer, so proxies never need
/// a full-size normalised copy of the mosaic. Values are not clamped at 0:
/// averaging keeps noise in the dense (dark) parts of a negative unbiased.
struct Scaler<'a> {
    data: &'a RawImageData,
    width: usize,
    cpp: usize,
    black: Vec<f32>,
    black_dim: (usize, usize, usize),
    /// Where the black-level repeat pattern starts (sensor pixels).
    black_origin: (usize, usize),
    white: Vec<f32>,
    /// Per-CFA-position white levels, when the file gives them.
    white_cfa: Option<(usize, usize)>,
    clip_threshold: f32,
}

impl<'a> Scaler<'a> {
    fn new(raw: &'a RawImage, clip_threshold: f32) -> Self {
        let bl = &raw.blacklevel;
        let white = raw.whitelevel.as_vec();
        let white_cfa = match &raw.photometric {
            RawPhotometricInterpretation::Cfa(c)
                if raw.cpp == 1 && white.len() > 1 && white.len() == c.cfa.width * c.cfa.height =>
            {
                Some((c.cfa.width, c.cfa.height))
            }
            _ => None,
        };
        Scaler {
            data: &raw.data,
            width: raw.width,
            cpp: raw.cpp,
            black: bl.as_vec(),
            black_dim: (bl.width.max(1), bl.height.max(1), bl.cpp.max(1)),
            black_origin: dng_active_origin(raw).unwrap_or((0, 0)),
            white,
            white_cfa,
            clip_threshold,
        }
    }

    /// Normalised value and clip flag of sample `s` at (`row`, `col`).
    #[inline]
    fn get(&self, row: usize, col: usize, s: usize) -> (f32, bool) {
        let i = (row * self.width + col) * self.cpp + s;
        let v = match self.data {
            RawImageData::Integer(d) => d[i] as f32,
            RawImageData::Float(d) => d[i],
        };
        let (bw, bh, bcpp) = self.black_dim;
        let (ox, oy) = self.black_origin;
        let (by, bx) = ((row + bh - oy % bh) % bh, (col + bw - ox % bw) % bw);
        let b = self
            .black
            .get((by * bw + bx) * bcpp + s.min(bcpp - 1))
            .copied()
            .unwrap_or(self.black[0]);
        let white = match self.white_cfa {
            Some((cw, ch)) => self.white[(row % ch) * cw + (col % cw)],
            None if self.cpp > 1 => self.white.get(s).copied().unwrap_or(self.white[0]),
            None => self.white[0],
        };
        let n = (v - b) / (white - b).max(1e-6);
        (n, n >= self.clip_threshold)
    }
}

/// Decode a RAW file's loaded [`RawImage`]. Takes ownership so the RAW
/// buffer can be freed before the demosaic allocates its output.
fn decode(
    path: &Path,
    mut raw: RawImage,
    exposure: Option<halid_core::model::Exposure>,
    opts: &DecodeOptions,
) -> Result<Decoded> {
    use rayon::prelude::*;
    let layout = Layout::of(path, &raw)?;
    let info = info(&raw, &layout, exposure);
    let sc = Scaler::new(&raw, opts.clip_threshold);
    let sensor = layout.mosaic.sensor();
    let frame = match (&layout.mosaic, opts.resolution) {
        (Mosaic::LinearRgb, resolution) => {
            // Full resolution only crops.
            let n = if resolution == Resolution::Full {
                1
            } else {
                sensor.block()
            };
            let (img, mask) = box_reduce_rgb(&sc, layout.crop, n);
            LinearFrame::new(img, Some(mask), 1.0 / n as f32)
        }
        (Mosaic::Cfa(config), Resolution::Proxy) => {
            let n = sensor.block();
            let (img, mask) =
                superpixel(|row, col| sc.get(row, col, 0), &config.cfa, layout.crop, n);
            LinearFrame::new(img, Some(mask), 1.0 / n as f32)
        }
        (Mosaic::Cfa(config), Resolution::Full) => {
            // The demosaic needs the whole normalised sensor; the clip mask
            // only the crop.
            let (w, h) = (raw.width, raw.height);
            let mut data = vec![0f32; w * h];
            data.par_chunks_mut(w).enumerate().for_each(|(row, out)| {
                for (col, v) in out.iter_mut().enumerate() {
                    *v = sc.get(row, col, 0).0;
                }
            });
            let crop = layout.crop;
            let mut mask = Mask::none(crop.d.w, crop.d.h);
            mask.data
                .par_chunks_mut(crop.d.w)
                .enumerate()
                .for_each(|(y, out)| {
                    for (x, m) in out.iter_mut().enumerate() {
                        *m = sc.get(crop.p.y + y, crop.p.x + x, 0).1;
                    }
                });
            drop(sc);
            raw.data = RawImageData::Integer(Vec::new());
            let pixels = PixF32::new_with(data, w, h);
            let rgb =
                match config.sensor {
                    SensorType::Bayer => {
                        PPGDemosaic::new().demosaic(&pixels, &config.cfa, &config.colors, crop)
                    }
                    SensorType::Xtrans => XTransMarkesteijnDemosaic::new(opts.xtrans_passes)
                        .demosaic(&pixels, &config.cfa, &config.colors, crop),
                };
            drop(pixels);
            // Demosaiced pixels next to a clipped sample are flagged too.
            let mask = mask.dilated(if sensor == Sensor::XTrans { 2 } else { 1 });
            LinearFrame::new(
                RgbImage::from_vec(rgb.width, rgb.height, rgb.data),
                Some(mask),
                1.0,
            )
        }
    };
    Ok(Decoded { frame, info })
}

/// n×n superpixel reduction of a CFA mosaic over `crop`. `get(row, col)`
/// returns the normalised sample and its clip flag.
fn superpixel(
    get: impl Fn(usize, usize) -> (f32, bool) + Sync,
    cfa: &CFA,
    crop: Rect,
    n: usize,
) -> (RgbImage, Mask) {
    use rayon::prelude::*;
    let (ow, oh) = (crop.d.w / n, crop.d.h / n);
    let mut img = RgbImage::new_filled(ow, oh, [0.0; 3]);
    let mut mask = Mask::none(ow, oh);
    img.data
        .par_chunks_mut(ow)
        .zip(mask.data.par_chunks_mut(ow))
        .enumerate()
        .for_each(|(by, (px, mk))| {
            for bx in 0..ow {
                let mut sum = [0f32; 3];
                let mut cnt = [0u32; 3];
                let mut clip = false;
                for dy in 0..n {
                    let row = crop.p.y + by * n + dy;
                    for dx in 0..n {
                        let col = crop.p.x + bx * n + dx;
                        let (v, c_flag) = get(row, col);
                        let c = cfa.color_at(row, col);
                        sum[c] += v;
                        cnt[c] += 1;
                        clip |= c_flag;
                    }
                }
                px[bx] = [0, 1, 2].map(|c| {
                    if cnt[c] > 0 {
                        sum[c] / cnt[c] as f32
                    } else {
                        0.0
                    }
                });
                mk[bx] = clip;
            }
        });
    (img, mask)
}

/// n×n box average of already-RGB data (linear DNG, sRAW); n = 1 crops.
fn box_reduce_rgb(sc: &Scaler, crop: Rect, n: usize) -> (RgbImage, Mask) {
    use rayon::prelude::*;
    let (ow, oh) = (crop.d.w / n, crop.d.h / n);
    let mut img = RgbImage::new_filled(ow, oh, [0.0; 3]);
    let mut mask = Mask::none(ow, oh);
    let inv = 1.0 / (n * n) as f32;
    img.data
        .par_chunks_mut(ow)
        .zip(mask.data.par_chunks_mut(ow))
        .enumerate()
        .for_each(|(by, (px, mk))| {
            for bx in 0..ow {
                let mut sum = [0f32; 3];
                let mut clip = false;
                for dy in 0..n {
                    for dx in 0..n {
                        for (c, s) in sum.iter_mut().enumerate() {
                            let (v, f) = sc.get(crop.p.y + by * n + dy, crop.p.x + bx * n + dx, c);
                            *s += v;
                            clip |= f;
                        }
                    }
                }
                px[bx] = sum.map(|s| s * inv);
                mk[bx] = clip;
            }
        });
    (img, mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    const XTRANS: &str = "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG";

    /// A file cut short once it's open doesn't change what rawler reads.
    /// Under a memory map, reading what was gone raised SIGBUS and ended
    /// the process, as a share that fails a read part-way does (#425).
    #[test]
    fn a_file_cut_short_after_opening_is_read_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("_1122942.RW2");
        let bytes: Vec<u8> = (0..1 << 20).map(|i| (i % 251) as u8).collect();
        std::fs::write(&path, &bytes).unwrap();
        let source = open(&path).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(0)
            .unwrap();
        assert!(source.buf() == bytes);
    }

    #[test]
    fn xtrans_phase_of_the_standard_pattern() {
        let cfa = CFA::new(XTRANS);
        assert_eq!(cfa.width, 6);
        let (ox, oy) = xtrans_phase(&cfa).unwrap();
        for by in 0..2 {
            for bx in 0..2 {
                let mut count = [0; 3];
                for dy in 0..3 {
                    for dx in 0..3 {
                        count[cfa.color_at(oy + 3 * by + dy, ox + 3 * bx + dx)] += 1;
                    }
                }
                assert_eq!(count, [2, 5, 2], "block {bx},{by} at phase {ox},{oy}");
            }
        }
        // A shifted pattern still finds a valid phase.
        assert!(xtrans_phase(&cfa.shift(1, 2)).is_some());
    }

    /// A mosaic of `rgb` on `cfa`, as a `get(row, col)` accessor.
    fn mosaic_from<'a>(
        rgb: &'a [[f32; 3]],
        w: usize,
        cfa: &CFA,
    ) -> impl Fn(usize, usize) -> (f32, bool) + Sync + 'a {
        let cfa = cfa.clone();
        move |row, col| {
            let v = rgb[row * w + col][cfa.color_at(row, col)];
            (v, v >= 0.98)
        }
    }

    #[test]
    fn superpixel_recovers_flat_colour_for_bayer_and_xtrans() {
        for (pattern, n) in [("RGGB", 2), ("GBRG", 2), (XTRANS, 3)] {
            let cfa = CFA::new(pattern);
            let (w, h) = (36, 24);
            let colour = [0.4, 0.2, 0.1];
            let rgb = vec![colour; w * h];
            let (img, mask) = superpixel(
                mosaic_from(&rgb, w, &cfa),
                &cfa,
                Rect::new(Point::new(0, 0), Dim2::new(w, h)),
                n,
            );
            assert_eq!((img.width, img.height), (w / n, h / n));
            assert_eq!(mask.count(), 0);
            for p in &img.data {
                for c in 0..3 {
                    assert!((p[c] - colour[c]).abs() < 1e-6, "{pattern}: {p:?}");
                }
            }
        }
    }

    #[test]
    fn superpixel_flags_blocks_with_a_clipped_sample() {
        let cfa = CFA::new("RGGB");
        let (w, h) = (8, 8);
        let mut rgb = vec![[0.5, 0.5, 0.5]; w * h];
        rgb[3 * w + 5] = [1.0, 1.0, 1.0];
        let (_, mask) = superpixel(
            mosaic_from(&rgb, w, &cfa),
            &cfa,
            Rect::new(Point::new(0, 0), Dim2::new(w, h)),
            2,
        );
        assert_eq!(mask.count(), 1);
        assert!(*mask.get(2, 1));
    }
}
