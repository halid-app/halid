//! Rendering a frame: its settings, before or after, stages 3–5 at a
//! size, and the picture as the views and the thumbnails take it.

use std::sync::Arc;

use halid_core::model::BeforeShows;
use halid_core::geometry::{Extent, ScanOptics, Stage3};
use halid_core::render::{negative_preview, output_stats, quantize_u8, render_encoded};
use halid_core::{ConversionSettings, FilmType, Geometry, OutputSpace, PreparedFrame, RgbImage};
use halid_state::RenderStats;

use crate::analysis::FrameMeta;
use crate::frames::{linear, prepare_key, prepare_params, proxies, resolve, Job, RenderError, Resolved};
use super::{Shared, Size, View, JPEG_QUALITY};

/// Stages 3–10 of a frame at a size, as a view: the JPEG, the 8-bit RGB it
/// encodes, and its statistics; a before's when asked for one.
pub(super) fn render(s: &Shared, job: &Job, size: Size, view: View, before: Option<BeforeShows>) -> Result<Rendering, RenderError> {
    let seed = job.frame.index;
    let (r, meta) = if view == View::CaptureNegative {
        // Stage 2 as it is: no base, levels or geometry needed.
        let p = proxies(&s.frames, &job.raw, job.flat.as_deref())?;
        let lin = linear(&s.frames, &p.key, size)?;
        (shown(negative_preview(&lin.image, &lin.clipped, &p.meta.frame.cam_to_2020), false, seed), p.meta.frame)
    } else {
        let Resolved { key, meta, settings, in_use } = resolve(&s.frames, job, before)?;
        // The capture as captured: no corners, turns or lens correction.
        let whole = Geometry::default();
        let stage3 = match view {
            View::Final | View::CaptureNegative => Stage3::cropped(&settings.geometry, settings.optics),
            View::Frame => Stage3 { geometry: &settings.geometry, optics: settings.optics, extent: Extent::Frame },
            View::CaptureConverted => Stage3::cropped(&whole, ScanOptics::default()),
        };
        let prepared = density(s, &key, size, &meta, stage3, &settings)?;
        let mut r = render_frame(&prepared, &meta, &settings, seed);
        r.stats.levels = Some(in_use);
        r.stats.points = Some(settings.levels);
        r.stats.density = halid_core::render::density_histogram(&prepared.density, &prepared.excluded, 2);
        (r, meta)
    };
    Ok(Rendering { jpeg: r.rgb.jpeg()?, rgb: r.rgb, stats: r.stats, capture: capture_of(&meta), encoded: r.encoded })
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
    shown(render_encoded(&prepared.density, &lut, &xf), settings.film == FilmType::Bw, seed)
}

/// A render encoded to sRGB as the screen shows it: dithered to 8 bits with
/// `seed`, and its statistics, a B&W frame's when `bw`.
fn shown(encoded: RgbImage, bw: bool, seed: u32) -> Rendered {
    let st = output_stats(&encoded, OutputSpace::Srgb, bw, 2);
    let rgb = RgbFrame { width: encoded.width, height: encoded.height, data: quantize_u8(&encoded, seed) };
    Rendered { rgb, stats: RenderStats { histogram: st.histogram, clip_low: st.clip_low, clip_high: st.clip_high, ev: st.ev, levels: None, points: None, density: Vec::new() }, encoded }
}

/// Stage 5 of a frame through `stage3`, with the base, film and B&W source
/// `settings` have (cached for the current strip and the next).
pub(super) fn density(s: &Shared, key: &str, size: Size, meta: &FrameMeta, stage3: Stage3, settings: &ConversionSettings) -> Result<Arc<PreparedFrame>, RenderError> {
    let k = (key.to_owned(), size, prepare_key(&stage3, settings.base, settings.film, settings.bw_source));
    if let Some(d) = s.densities.lock().unwrap().get(&k) {
        return Ok(d);
    }
    let linear = linear(&s.frames, key, size)?;
    let d = Arc::new(linear.prepare(&prepare_params(stage3, settings, meta)));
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

impl RgbFrame {
    /// As the views get it: a quality-90 JPEG (§9.4).
    pub fn jpeg(&self) -> std::io::Result<Vec<u8>> {
        halid_io::encode_jpeg(halid_io::Layout::rgb(self.width as u32, self.height as u32), &self.data, JPEG_QUALITY, &halid_io::Embedded::NONE)
    }
}
