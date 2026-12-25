//! RAW to linear camera RGB (§8 stage 1). SPEC: the orientation tag is ignored, as rawler does.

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
    #[error("could not read {path}: {error}")]
    Io {
        path: String,
        error: std::io::Error,
    },
    #[error("rawler could not decode {path}: {message}")]
    Decode {
        path: String,
        message: String,
    },
    #[error("unsupported RAW layout in {path}: {what}")]
    Unsupported {
        path: String,
        what: String,
    },
}

pub type Result<T> = std::result::Result<T, RawError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sensor {
    Bayer,
    XTrans,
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

#[derive(Clone, Debug, PartialEq)]
pub struct RawInfo {
    pub make: String,
    pub model: String,
    pub sensor: Sensor,
    /// As rawler names it: `RGGB`, or 36 letters for X-Trans.
    pub cfa: String,
    /// Full resolution, after the default crop.
    pub width: usize,
    pub height: usize,
    pub bits_per_sample: usize,
    pub black_levels: Vec<f32>,
    pub white_levels: Vec<f32>,
    /// DNG `ColorMatrix` convention, the D65 calibration first.
    pub xyz_to_cam: Option<Mat3>,
    pub matrix_illuminant: Option<String>,
    /// When its EXIF records the time at least: each frame's base follows it (FR-CONV-02).
    pub exposure: Option<halid_core::model::Exposure>,
    pub notes: Vec<String>,
}

impl RawInfo {
    /// Identity, with a note, when the file has no usable colour matrix.
    pub fn cam_to_rec2020(&self) -> Mat3 {
        self.xyz_to_cam
            .as_ref()
            .and_then(color::camera_to_rec2020)
            .unwrap_or(color::IDENTITY)
    }

    /// In camera RGB, for the B&W path.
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
    /// ½ or ⅓ the linear size.
    Proxy,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecodeOptions {
    pub resolution: Resolution,
    /// SPEC: §8 note 1 gives no threshold; 0.98 allows for sensors saturating a little below white.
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

#[derive(Clone, Debug)]
pub struct Decoded {
    pub frame: LinearFrame,
    pub info: RawInfo,
}

pub fn decode_file(path: &Path, opts: &DecodeOptions) -> Result<Decoded> {
    let (raw, exposure) = load(path)?;
    // rawler's demosaics can panic too.
    guarded(path, || Ok(decode(path, raw, exposure, opts)))?
}

/// Decodes the image too: rawler has no metadata-only path for every format.
pub fn probe_file(path: &Path) -> Result<RawInfo> {
    let (raw, exposure) = load(path)?;
    Ok(info(&raw, &Layout::of(path, &raw)?, exposure))
}

/// The camera's own JPEG, as 8-bit RGB.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

/// Shown before a frame is converted (FR-IMP-03); it is the negative, as the camera saw it.
pub fn embedded_preview(path: &Path, max_long_edge: u32) -> Result<Option<Preview>> {
    let image = with_decoder(path, |source, decoder, params| {
        match decoder.preview_image(source, params)? {
            Some(image) => Ok(Some(image)),
            None => decoder.thumbnail_image(source, params),
        }
    })?;
    Ok(image.map(|image| preview(image, max_long_edge)))
}

/// What a folder listing needs (FR-IMP-02), read without decoding the image.
#[derive(Clone, Debug, PartialEq)]
pub struct Glance {
    /// The camera, as "Nikon Z 6II".
    pub camera: Option<String>,
    /// EXIF `DateTimeOriginal`: when the frame was scanned.
    pub captured: Option<halid_core::model::DateTime>,
    /// When its EXIF records the time at least.
    pub exposure: Option<halid_core::model::Exposure>,
    /// The smallest embedded image, at most [`GLANCE_LONG_EDGE`] on its long edge.
    pub thumbnail: Option<Preview>,
}

pub const GLANCE_LONG_EDGE: u32 = 256;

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

/// From the metadata alone: what tells a renamed file apart (FR-DATA-07).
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

/// What an export copies into its EXIF (FR-EXP-07), from the metadata alone.
pub fn scan_exif(path: &Path) -> Result<halid_core::model::ScanExif> {
    with_decoder(path, |source, decoder, params| {
        Ok(scan_exif_of(decoder.raw_metadata(source, params)?))
    })
}

/// The lens the camera recorded, else the one rawler knows from its ID.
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

/// None without a time; a rational over 0, or a value of 0, isn't one.
fn exposure_of(e: &rawler::exif::Exif) -> Option<halid_core::model::Exposure> {
    let value = |r: rawler::formats::tiff::Rational| {
        (r.n != 0 && r.d != 0).then_some(r.n as f32 / r.d as f32)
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

/// rawler panics on some malformed inputs: one file's mustn't take the whole batch down.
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

/// Metadata that can't be read leaves out the exposure, not the image.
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

/// Read whole, not memory-mapped: a read that fails under a map raises SIGBUS (NFR-REL-03).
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

/// Where DNG anchors `CFAPattern` and `BlackLevel`; `None` for formats anchored at the origin.
fn dng_active_origin(raw: &RawImage) -> Option<(usize, usize)> {
    (raw.camera.mode == "dng")
        .then(|| raw.active_area.map(|a| (a.p.x, a.p.y)))
        .flatten()
}

/// Works around rawler 0.8.0, which shifts a DNG's `CFAPattern` by +offset where DNG needs −.
fn sensor_cfa(raw: &RawImage, cfa: &CFA) -> CFA {
    match dng_active_origin(raw) {
        Some((left, top)) => {
            let back = |off: usize, n: usize| (n - (2 * off) % n) % n;
            cfa.shift(back(left, cfa.width), back(top, cfa.height))
        }
        None => cfa.clone(),
    }
}

enum Mosaic {
    /// Its pattern anchored at the sensor origin ([`sensor_cfa`]).
    Cfa(Box<CFAConfig>),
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

struct Layout {
    mosaic: Mosaic,
    /// On the superpixel grid in whole blocks: a proxy covers what full resolution does.
    crop: Rect,
}

impl Layout {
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
        // A tag with no values parses, but leaves nothing to scale by.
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

/// The 3×3 grid whose blocks each hold R, G and B, the most balanced (2 R, 5 G, 2 B) first.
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

/// SPEC: D65 first, else another illuminant's unadapted: film dyes aren't colorimetric (§8 note 9).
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

/// Per sample from the RAW buffer, no normalised copy; not clamped at 0, so averages stay unbiased.
struct Scaler<'a> {
    data: &'a RawImageData,
    width: usize,
    cpp: usize,
    black: Vec<f32>,
    black_dim: (usize, usize, usize),
    /// Where the black-level pattern starts, in sensor pixels.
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

    /// Normalised value and clip flag.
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

/// Takes ownership so the RAW buffer is freed before the demosaic allocates.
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
            // The demosaic needs the whole normalised sensor; the clip mask only the crop.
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

/// For already-RGB data (linear DNG, sRAW); n = 1 crops.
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

    /// Under a memory map this raised SIGBUS and ended the process (#425).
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
