//! Rendering a frame: its settings, before or after, stages 3–5 at a
//! size, and the picture as the views and the thumbnails take it.

use std::sync::Arc;

use halid_core::model::BeforeShows;
use halid_core::geometry::{Extent, ScanOptics, Stage3};
use halid_core::render::{negative_preview, output_stats, quantize_u8, render_encoded};
use halid_core::{ConversionSettings, FilmType, Geometry, LabCorrection, Levels, OutputSpace, PrepareParams, PreparedFrame, RgbImage};
use halid_state::RenderStats;

use crate::analysis::FrameMeta;
use crate::frames::{conversion, linear, prepare_key, proxies, Job, RenderError};
use super::{Shared, Size, View, JPEG_QUALITY};

/// The job as a before shows it (FR-VIEW-01): every correction off, the
/// geometry kept.
pub(super) fn before_job(job: &Job, before: Option<BeforeShows>) -> Job {
    let mut job = job.clone();
    if before.is_some() {
        let edit = &mut job.frame.edit;
        (edit.lab, edit.levels, edit.fine_tune) = (LabCorrection::default(), None, Default::default());
    }
    job
}

/// Stages 3–10 of a frame at a size, as a view: the JPEG, the 8-bit RGB it
/// encodes, and its statistics. A before is the auto result, or the plain
/// inversion: the base and fixed levels.
pub(super) fn render(s: &Shared, job: &Job, size: Size, view: View, before: Option<BeforeShows>) -> Result<Rendering, RenderError> {
    let job = &before_job(job, before);
    let f = &job.frame;
    let p = proxies(&s.frames, &job.raw, job.flat.as_deref())?;
    let meta = &p.meta.frame;
    if view == View::CaptureNegative {
        // Stage 2 as it is: no base, levels or geometry needed.
        let lin = linear(&s.frames, &p.key, size)?;
        let encoded = negative_preview(&lin.image, &lin.clipped, &meta.cam_to_2020);
        let st = output_stats(&encoded, OutputSpace::Srgb, false, 2);
        let rgb = RgbFrame { width: encoded.width, height: encoded.height, data: quantize_u8(&encoded, f.index) };
        let jpeg = halid_io::encode_jpeg(halid_io::Layout::rgb(rgb.width as u32, rgb.height as u32), &rgb.data, JPEG_QUALITY, &halid_io::Embedded::NONE)?;
        let stats = RenderStats { histogram: st.histogram, clip_low: st.clip_low, clip_high: st.clip_high, ev: st.ev, levels: None, points: None, density: Vec::new() };
        return Ok(Rendering { jpeg, rgb, stats, capture: capture_of(meta), encoded });
    }
    let (settings, in_use) = conversion_before(s, job, &p.key, meta, before)?;
    // The capture as captured: no corners, turns or lens correction.
    let whole = Geometry::default();
    let stage3 = match view {
        View::Final | View::CaptureNegative => Stage3::cropped(&settings.geometry, settings.optics),
        View::Frame => Stage3 { geometry: &settings.geometry, optics: settings.optics, extent: Extent::Frame },
        View::CaptureConverted => Stage3::cropped(&whole, ScanOptics::default()),
    };
    let prepared = density(s, &p.key, size, meta, stage3, &settings)?;
    let mut r = render_frame(&prepared, meta, &settings, f.index);
    r.stats.levels = Some(in_use);
    r.stats.points = Some(settings.levels);
    r.stats.density = halid_core::render::density_histogram(&prepared.density, &prepared.excluded, 2);
    let jpeg = halid_io::encode_jpeg(halid_io::Layout::rgb(r.rgb.width as u32, r.rgb.height as u32), &r.rgb.data, JPEG_QUALITY, &halid_io::Embedded::NONE)?;
    Ok(Rendering { jpeg, rgb: r.rgb, stats: r.stats, capture: capture_of(meta), encoded: r.encoded })
}

/// [`conversion`] as a before shows it: the plain inversion is the base
/// and fixed levels (FR-VIEW-01).
pub(super) fn conversion_before(s: &Shared, job: &Job, key: &str, meta: &FrameMeta, before: Option<BeforeShows>) -> Result<(ConversionSettings, Levels), RenderError> {
    let (mut settings, in_use) = conversion(&s.frames, job, key, meta)?;
    // The plain inversion has no recipe either (FR-ADJ-06): an auto before has it.
    if before == Some(BeforeShows::Uncorrected) {
        (settings.levels, settings.lab) = (Levels::PLAIN, LabCorrection::default());
    }
    Ok((settings, in_use))
}

/// A render: the JPEG, the 8-bit RGB it encodes, its statistics, and the
/// size of the capture it came from.
pub(super) struct Rendering {
    pub(super) jpeg: Vec<u8>,
    pub(super) rgb: RgbFrame,
    pub(super) stats: RenderStats,
    pub(super) capture: [u32; 2],
    /// The render before quantising: what the clipping masks are taken from.
    pub(super) encoded: RgbImage,
}

/// A capture's full-resolution size.
pub(super) fn capture_of(meta: &FrameMeta) -> [u32; 2] {
    [meta.width as u32, meta.height as u32]
}

/// A frame rendered for the screen: 8-bit sRGB, what it shows, and the
/// encoded render it was quantised from.
pub struct Rendered {
    pub rgb: RgbFrame,
    pub stats: RenderStats,
    pub encoded: RgbImage,
}

/// Stages 6–10 of a prepared frame (its stage-5 density) with these
/// settings, to sRGB, dithered with `seed`: what a preview shows, before
/// JPEG encoding. The CLI's renders run the same stages.
pub fn render_frame(prepared: &PreparedFrame, meta: &FrameMeta, settings: &ConversionSettings, seed: u32) -> Rendered {
    let lut = settings.lut();
    let xf = settings.output_transform(&meta.cam_to_2020, OutputSpace::Srgb);
    let encoded = render_encoded(&prepared.density, &lut, &xf);
    let st = output_stats(&encoded, OutputSpace::Srgb, settings.film == FilmType::Bw, 2);
    let rgb = RgbFrame { width: encoded.width, height: encoded.height, data: quantize_u8(&encoded, seed) };
    Rendered { rgb, stats: RenderStats { histogram: st.histogram, clip_low: st.clip_low, clip_high: st.clip_high, ev: st.ev, levels: None, points: None, density: Vec::new() }, encoded }
}

/// Stage 5 of a frame through `stage3`, with the base, film and B&W source
/// `settings` have (cached for the current strip and the next).
pub(super) fn density(s: &Shared, key: &str, size: Size, meta: &FrameMeta, stage3: Stage3, settings: &ConversionSettings) -> Result<Arc<PreparedFrame>, RenderError> {
    let (base, film, bw_source) = (settings.base, settings.film, settings.bw_source);
    let k = (key.to_owned(), size, prepare_key(&stage3, base, film, bw_source));
    if let Some(d) = s.densities.lock().unwrap().get(&k) {
        return Ok(d);
    }
    let linear = linear(&s.frames, key, size)?;
    let d = Arc::new(linear.prepare(&PrepareParams { stage3, base, film, bw_source, luma: meta.luma }));
    s.densities.lock().unwrap().insert(k, d.clone());
    Ok(d)
}

/// 8-bit RGB, interleaved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbFrame {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}
