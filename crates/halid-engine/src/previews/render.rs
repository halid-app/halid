//! Rendering a frame: before or after, stages 3–5 at a size, and the picture views take.

use std::sync::{Arc, Mutex};

use halid_core::geometry::{Crop, Extent, ScanOptics, Stage3};
use halid_core::model::BeforeShows;
use halid_core::render::{
    negative_preview, negative_preview_on, output_stats, quantize_u8, render_encoded,
};
use halid_core::{
    ConversionSettings, FilmType, Geometry, LinearFrame, OutputSpace, PreparedFrame, RgbImage,
};
use halid_state::RenderStats;

use super::{PixelSize, Proxy, Shared, View, JPEG_QUALITY};
use crate::analysis::FrameMeta;
use crate::cache::Lru;
use crate::frames::{
    linear, prepare_key, prepare_params, proxies, resolve, Job, RenderError, Resolved,
};

/// The capture as captured: no corners, turns or lens correction.
fn whole_capture() -> Stage3<'static> {
    static WHOLE: std::sync::LazyLock<Geometry> = std::sync::LazyLock::new(Geometry::default);
    Stage3::cropped(&WHOLE, ScanOptics::default())
}

/// Every view but the negative, which is stage 2 as it is.
#[derive(Clone, Copy, Debug)]
enum Converted {
    Final,
    Frame,
    Capture,
}

impl Converted {
    fn of(view: View) -> Option<Self> {
        match view {
            View::Final => Some(Self::Final),
            View::Frame => Some(Self::Frame),
            View::CaptureConverted => Some(Self::Capture),
            View::CaptureNegative => None,
        }
    }
}

fn stage3_of(view: Converted, settings: &ConversionSettings) -> Stage3<'_> {
    match view {
        Converted::Final => Stage3::cropped(&settings.geometry, settings.optics),
        Converted::Frame => Stage3 {
            geometry: &settings.geometry,
            optics: settings.optics,
            extent: Extent::Frame,
        },
        Converted::Capture => whole_capture(),
    }
}

/// `rect` normalised to the view; crop mode's is always shown whole, so it has none.
pub(super) fn region_of(
    view: View,
    settings: &ConversionSettings,
    rect: Crop,
) -> Option<Stage3<'_>> {
    let extent = Extent::Region(rect);
    match view {
        View::Final => Some(Stage3 {
            extent,
            ..Stage3::cropped(&settings.geometry, settings.optics)
        }),
        View::Frame => None,
        View::CaptureNegative | View::CaptureConverted => Some(Stage3 {
            extent,
            ..whole_capture()
        }),
    }
}

/// The capture view's picture: balanced on `white` for part of a capture, else on its own.
pub(super) fn negative(
    stage3: &Stage3,
    source: &LinearFrame,
    px: PixelSize,
    white: Option<[f32; 3]>,
    meta: &FrameMeta,
    seed: u32,
) -> RgbFrame {
    let (image, clipped) = halid_core::geometry::apply_sized(
        stage3,
        &source.image,
        &source.clipped,
        source.scale,
        px.into(),
    );
    let negative = match white {
        Some(white) => negative_preview_on(&image, white, &meta.cam_to_2020),
        None => negative_preview(&image, &clipped, &meta.cam_to_2020),
    };
    shown(negative, false, seed).rgb
}

/// Stages 3–10 at a proxy's size: the PNG and its statistics, and a before's when asked.
pub(super) fn render(
    s: &Shared,
    job: &Job,
    proxy: Proxy,
    view: View,
    before: Option<BeforeShows>,
) -> Result<Rendering, RenderError> {
    let seed = job.frame.index;
    let (r, meta) = match Converted::of(view) {
        None => {
            // Stage 2 as it is: no base, levels or geometry needed.
            let p = proxies(&s.frames, &job.raw, job.flat.as_deref())?;
            let lin = linear(&s.frames, &p.key, proxy)?;
            (
                shown(
                    negative_preview(&lin.image, &lin.clipped, &p.meta.frame.cam_to_2020),
                    false,
                    seed,
                ),
                p.meta.frame,
            )
        }
        Some(view) => {
            let Resolved {
                key,
                meta,
                settings,
                in_use,
            } = resolve(&s.frames, job, before)?;
            let prepared = density(s, &key, proxy, &meta, stage3_of(view, &settings), &settings)?;
            let mut r = render_frame(&prepared, &meta, &settings, seed);
            r.stats.levels = Some(in_use);
            r.stats.points = Some(settings.levels);
            r.stats.density =
                halid_core::render::density_histogram(&prepared.density, &prepared.excluded, 2);
            (r, meta)
        }
    };
    Ok(Rendering {
        png: r.rgb.png()?,
        stats: r.stats,
        capture: capture_of(&meta),
        encoded: r.encoded,
    })
}

/// A view at exactly the pixels it's shown at (§9.4), before a source is chosen.
pub(super) struct Sized {
    pub(super) key: String,
    meta: FrameMeta,
    /// `None` for the negative.
    converted: Option<(Converted, ConversionSettings)>,
    /// The pixels, never more than the frame's own.
    pub(super) px: PixelSize,
    /// Output pixels per full-resolution pixel: what a source needs.
    pub(super) scale: f32,
    seed: u32,
}

/// Proxies' key, pixels, and what stages 3–5 depend on.
pub(super) type SizedKey = (String, PixelSize, String);

/// Kept so a correction re-runs stages 6–10 only ([`Sized::render_kept`]).
pub(super) type Densities = Mutex<Lru<SizedKey, Arc<PreparedFrame>>>;

#[derive(Clone, Copy, Debug)]
pub(super) enum Target {
    /// Exactly these: a view's box.
    Exactly(PixelSize),
    /// The output's shape, this many across its long edge: a thumbnail.
    LongEdge(u32),
}

impl Sized {
    pub(super) fn new(
        s: &Shared,
        job: &Job,
        view: View,
        before: Option<BeforeShows>,
        target: Target,
    ) -> Result<Self, RenderError> {
        let (key, meta, converted) = match Converted::of(view) {
            None => {
                let p = proxies(&s.frames, &job.raw, job.flat.as_deref())?;
                (p.key, p.meta.frame, None)
            }
            Some(view) => {
                let Resolved {
                    key,
                    meta,
                    settings,
                    ..
                } = resolve(&s.frames, job, before)?;
                (key, meta, Some((view, settings)))
            }
        };
        let shown = match &converted {
            Some((view, settings)) => shown_size(&meta, &stage3_of(*view, settings)),
            None => shown_size(&meta, &whole_capture()),
        };
        let (px, scale) = fitted(target, shown);
        Ok(Self {
            key,
            meta,
            converted,
            px,
            scale,
            seed: job.frame.index,
        })
    }

    /// No more pixels than a source that has only `scale` per full-resolution pixel.
    pub(super) fn at_most(mut self, scale: f32) -> Self {
        if self.scale > scale {
            let k = scale / self.scale;
            self.px = self.px.map(|v| ((v as f32 * k).round() as u32).max(1));
            self.scale = scale;
        }
        self
    }

    fn density_key(&self, view: Converted, settings: &ConversionSettings) -> SizedKey {
        (
            self.key.clone(),
            self.px,
            prepare_key(
                &stage3_of(view, settings),
                settings.base,
                settings.film,
                settings.bw_source,
            ),
        )
    }

    /// A look change since re-runs only stages 6–10, as on the GPU (§9.4).
    pub(super) fn render_kept(&self, kept: &Densities) -> Option<RgbFrame> {
        let (view, settings) = self.converted.as_ref()?;
        let prepared = kept
            .lock()
            .unwrap()
            .get(&self.density_key(*view, settings))?;
        Some(render_frame(&prepared, &self.meta, settings, self.seed).rgb)
    }

    /// `source` decoded at any scale with the pixels this needs; its density kept in `kept`.
    pub(super) fn render(&self, source: &LinearFrame, kept: Option<&Densities>) -> RgbFrame {
        match &self.converted {
            Some((view, settings)) => {
                let prepared = Arc::new(source.prepare_sized(
                    &prepare_params(stage3_of(*view, settings), settings, &self.meta),
                    self.px.into(),
                ));
                if let Some(kept) = kept {
                    kept.lock()
                        .unwrap()
                        .insert(self.density_key(*view, settings), prepared.clone());
                }
                render_frame(&prepared, &self.meta, settings, self.seed).rgb
            }
            None => negative(
                &whole_capture(),
                source,
                self.px,
                None,
                &self.meta,
                self.seed,
            ),
        }
    }
}

/// Turned as shown, in full-resolution pixels.
pub(super) fn shown_size(meta: &FrameMeta, stage3: &Stage3) -> [f64; 2] {
    stage3
        .geometry
        .resolve([meta.width as f64, meta.height as f64], stage3.optics)
        .shown_size(stage3.extent)
}

/// As asked, or the output's own when it has fewer; and their scale.
pub(super) fn fitted(target: Target, shown: [f64; 2]) -> (PixelSize, f32) {
    let px = match target {
        Target::Exactly(px) => px,
        Target::LongEdge(n) => {
            let [across, down] =
                shown.map(|v| (v * n as f64 / shown[0].max(shown[1])).round() as u32);
            PixelSize::new(across, down)
        }
    };
    let scale = (px.across as f64 / shown[0]).max(px.down as f64 / shown[1]);
    if scale <= 1.0 {
        (px.map(|v| v.max(1)), scale as f32)
    } else {
        let [across, down] = shown.map(|v| (v.round() as u32).max(1));
        (PixelSize::new(across, down), 1.0)
    }
}

pub(super) struct Rendering {
    pub(super) png: Vec<u8>,
    pub(super) stats: RenderStats,
    pub(super) capture: [u32; 2],
    /// The render before quantising: what the clipping masks are taken from.
    pub(super) encoded: RgbImage,
}

pub(super) fn capture_of(meta: &FrameMeta) -> [u32; 2] {
    [meta.width as u32, meta.height as u32]
}

/// 8-bit sRGB for the screen, and the encoded render it was quantised from.
pub struct Rendered {
    pub rgb: RgbFrame,
    pub stats: RenderStats,
    pub encoded: RgbImage,
}

/// Stages 6–10 of a stage-5 density, dithered with `seed`: what a preview shows.
pub fn render_frame(
    prepared: &PreparedFrame,
    meta: &FrameMeta,
    settings: &ConversionSettings,
    seed: u32,
) -> Rendered {
    let lut = settings.lut();
    let xf = settings.output_transform(&meta.cam_to_2020, OutputSpace::Srgb);
    shown(
        render_encoded(&prepared.density, &lut, &xf),
        settings.film == FilmType::Bw,
        seed,
    )
}

/// Dithered to 8 bits with `seed`, with its statistics (a B&W frame's when `bw`).
fn shown(encoded: RgbImage, bw: bool, seed: u32) -> Rendered {
    let st = output_stats(&encoded, OutputSpace::Srgb, bw, 2);
    let rgb = RgbFrame {
        width: encoded.width,
        height: encoded.height,
        data: quantize_u8(&encoded, seed),
    };
    Rendered {
        rgb,
        stats: RenderStats {
            histogram: st.histogram,
            clip_low: st.clip_low,
            clip_high: st.clip_high,
            ev: st.ev,
            levels: None,
            points: None,
            density: Vec::new(),
        },
        encoded,
    }
}

/// Stage 5 through `stage3`, cached for this strip, the next and a few details (§9.4).
pub(super) fn density(
    s: &Shared,
    key: &str,
    proxy: Proxy,
    meta: &FrameMeta,
    stage3: Stage3,
    settings: &ConversionSettings,
) -> Result<Arc<PreparedFrame>, RenderError> {
    let kept = match proxy {
        Proxy::Tile => &s.tile_densities,
        Proxy::Detail => &s.detail_densities,
    };
    let k = (
        key.to_owned(),
        prepare_key(&stage3, settings.base, settings.film, settings.bw_source),
    );
    if let Some(d) = kept.lock().unwrap().get(&k) {
        return Ok(d);
    }
    let linear = linear(&s.frames, key, proxy)?;
    let d = Arc::new(linear.prepare(&prepare_params(stage3, settings, meta)));
    kept.lock().unwrap().insert(k, d.clone());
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
    /// As the views get it: a PNG, every sample as rendered (§9.4).
    pub fn png(&self) -> std::io::Result<Vec<u8>> {
        halid_io::encode_png_rgb(self.width as u32, self.height as u32, &self.data)
    }

    /// As a thumbnail is kept: a quality-90 JPEG.
    pub fn jpeg(&self) -> std::io::Result<Vec<u8>> {
        halid_io::encode_jpeg(
            halid_io::Layout::rgb(self.width as u32, self.height as u32),
            &self.data,
            JPEG_QUALITY,
            &halid_io::Embedded::NONE,
        )
    }
}

#[cfg(test)]
mod tests {
    use halid_core::model::ConversionSettings;
    use halid_core::{BwSource, FilmType, Geometry, LabConfig, LabCorrection, Levels};
    use halid_io::dng::{Cfa, Synthetic};

    use super::super::{Previews, DETAIL_DENSITIES};
    use super::*;

    /// Stepping through Edit keeps a few detail densities, out of the tiles' room (#512).
    #[test]
    fn details_keep_to_their_own_few_densities() {
        let dir = tempfile::tempdir().unwrap();
        let raw = dir.path().join("DSC_0001.dng");
        let grey = halid_core::RgbImage::from_vec(96, 64, vec![[0.2; 3]; 96 * 64]);
        let synthetic = Synthetic {
            cfa: Cfa::Bayer,
            make: "Halid",
            model: "synthetic",
            captured: None,
            exposure: None,
        };
        halid_io::dng::write_linear(&raw, &grey, &synthetic).unwrap();
        let previews = Previews::start(dir.path().join("cache"), 1, |_| {});
        let s = &previews.shared;
        let p = crate::frames::proxies(&s.frames, &raw, None).unwrap();
        let geometry = Geometry::default();
        // A base each: a density each, as a frame each would be.
        for i in 0..19 {
            let settings = ConversionSettings {
                film: FilmType::C41,
                base: [0.5, 0.4, 0.3 + i as f32 / 100.0],
                levels: Levels::PLAIN,
                lab: LabCorrection::default(),
                lab_config: LabConfig::default(),
                print: Default::default(),
                geometry: geometry.clone(),
                optics: ScanOptics::default(),
                bw_source: BwSource::Luminance,
            };
            let stage3 = Stage3::cropped(&geometry, settings.optics);
            density(s, &p.key, Proxy::Detail, &p.meta.frame, stage3, &settings).unwrap();
        }
        assert_eq!(s.detail_densities.lock().unwrap().len(), DETAIL_DENSITIES);
    }
}
