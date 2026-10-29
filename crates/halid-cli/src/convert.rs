//! Headless roll conversion: the M0 exit criterion.
//!
//! ```text
//! 1. list RAW files; load the scan folder's state (.halid/scan.json and
//!    the variant), migrating an M0 roll.json, or start fresh
//! 2. flat-field: decode, low-pass, validate (FR-LENS-01/03); optional
//! 3. analysis on proxies: decode → flat → find the frame and its base
//!    (FR-GEO-01), then the roll's second look at the frames detection
//!    wasn't sure of; the frames without placed corners take the detected
//! 4. base = per-channel median of the frame samples (FR-CONV-02)
//! 5. stages 3–5 on ~1024 px analysis images → masked stats → roll levels
//!    (steps 3–5 are `halid_engine::analysis`, which the app uses too)
//! 6. export each non-skipped frame: decode (full or proxy) → stages 2–10
//! 7. optionally save the variant and scan.json (atomic)
//! ```
//!
//! The variant is `--variant`, else the roll's pick when the scan is in a
//! library, else `default` (§9.6).
//!
//! SPEC: FR-EXP-03 makes *accepted* frames the default export scope. Frames
//! can't be accepted headlessly, so `halid convert` exports every frame that
//! isn't skipped. Files are named by the template (`--template`, FR-EXP-04)
//! with the app's own rules (`halid_state::template`): `{original}` by default,
//! lowercase with underscores, clashes numbered `_2`, `_3`.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use anyhow::{bail, Context, Result};
use halid_core::levels::OutlierRejection;
use halid_core::model::{
    ExportFormat, IfExists, OutputSpec,
    BaseMode, BaseSettings, FrameEdit, FrameId, LevelsMode, RollId, RollMeta, Scan, ScanFile, ScanId, Variant, VariantId, VariantMeta,
};
use halid_core::detect::Prior;
use halid_core::geometry::{CornerOrigin, Geometry, Perspective, ScanOptics, Stage3};
use halid_core::pipeline::frame_levels;
use halid_core::{BwSource, ClipFractions, FilmType, FrameStats, LabConfig, Levels, OutputSpace, PrepareParams, StepConvention};
use halid_engine::analysis::{self, FrameAnalysis, StatsParams};
use halid_io::{Placed, RandomIds, ScanStore, TiffCompression};
use halid_raw::{DecodeOptions, Resolution};
use rayon::prelude::*;

use halid_io::folder;
use crate::steps::StepSpec;

/// Long edge of the analysis proxy used for statistics (the tile proxy,
/// §9.4).
pub const ANALYSIS_LONG_EDGE: usize = analysis::TILE_LONG_EDGE;

/// Memory budget for concurrent proxy decodes in the analysis pass. A proxy
/// decode peaks at roughly 9 bytes per sensor pixel (RAW buffer, proxy,
/// masks); each decode still uses every core. Keeps a 60 MP roll well
/// inside NFR-MEM-01 (< 3 GB).
pub const ANALYSIS_BUDGET_BYTES: usize = 1 << 30;

fn analysis_concurrency(sensor_pixels: usize) -> usize {
    (ANALYSIS_BUDGET_BYTES / (sensor_pixels.max(1) * 9)).clamp(1, 4)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    /// 16-bit TIFF.
    Tiff,
    /// 8-bit JPEG (dithered).
    Jpeg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputSize {
    /// Full resolution, high-quality demosaic.
    Full,
    /// Superpixel proxy (1/2 or 1/3 size); fast previews.
    Proxy,
}

/// A base eyedropper region: frame key (as in `--steps`) and a rectangle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseRegion {
    pub frame: String,
    pub rect: halid_core::PixelRect,
}

impl std::str::FromStr for BaseRegion {
    type Err = String;
    /// `FRAME:x,y,w,h`, e.g. `f001:0,0,6000,150`.
    fn from_str(s: &str) -> Result<Self, String> {
        let (frame, rect) = s.split_once(':').ok_or("expected FRAME:x,y,w,h")?;
        let v: Vec<usize> = rect.split(',').map(|t| t.trim().parse::<usize>()).collect::<Result<_, _>>().map_err(|_| "x,y,w,h must be integers")?;
        if v.len() != 4 || v[2] == 0 || v[3] == 0 {
            return Err("expected FRAME:x,y,w,h with w, h > 0".into());
        }
        Ok(BaseRegion { frame: frame.trim().to_string(), rect: halid_core::PixelRect::new(v[0], v[1], v[2], v[3]) })
    }
}

#[derive(Clone, Debug)]
pub struct ConvertOptions {
    /// The scan folder: RAW files, one frame per file.
    pub scan_dir: PathBuf,
    /// The variant to render: `None` for the roll's pick when the scan is in
    /// the library, else `default`.
    pub variant: Option<VariantId>,
    /// `None`: keep the variant's film type (a new variant takes it from the
    /// stock, else C-41).
    pub film: Option<FilmType>,
    pub flat: Option<PathBuf>,
    pub steps: Vec<StepSpec>,
    pub out_dir: PathBuf,
    pub levels: Option<LevelsMode>,
    pub clip: Option<ClipFractions>,
    pub space: OutputSpace,
    pub format: OutputFormat,
    pub jpeg_quality: u8,
    pub compression: TiffCompression,
    pub size: OutputSize,
    /// Manual roll base (linear camera RGB, after flat-field).
    pub base: Option<[f32; 3]>,
    /// Eyedropper (FR-CONV-03): sample the base from a region of one frame,
    /// in full-resolution source pixels (uncropped, before rotation).
    pub base_region: Option<BaseRegion>,
    /// B&W source channel (FR-CONV-05); `None` keeps the variant's.
    pub bw_source: Option<BwSource>,
    pub lab_config: LabConfig,
    /// How `--steps` and the readouts express steps (FR-LAB-05).
    pub convention: StepConvention,
    /// Save the variant and `scan.json`.
    pub save: bool,
    /// Leave outlier frames out of the roll-level statistics (prototype;
    /// see [`OutlierRejection`]). `false` gives plain FR-LVL-01 pooling.
    pub outlier_rejection: bool,
    /// Crop rectangle `[x0, y0, x1, y1]` in full-resolution source pixels,
    /// set as the quad of every frame that has none (manual crop,
    /// FR-GEO-02, until frame detection lands).
    pub crop: Option<[f32; 4]>,
    /// Quarter turns clockwise per frame key (FR-GEO-03).
    pub rotate: Vec<(String, i32)>,
    /// Straightening in degrees per frame key (FR-GEO-04).
    pub straighten: Vec<(String, f32)>,
    /// Every frame's perspective (FR-LENS-04); `None` keeps each frame's.
    pub perspective: Option<Perspective>,
    /// The lens's k1 (FR-LENS-05); `None`: the scan's setup's.
    pub k1: Option<f32>,
    /// The captures are mirror images of the film, whatever the scan's
    /// setup says (FR-GEO-03).
    pub mirrored: bool,
    /// Print-curve override for tuning experiments; `None` = the look's.
    pub print: Option<halid_core::PrintCurve>,
    /// What to do with a file that's there (FR-EXP-04): never overwritten
    /// silently.
    pub if_exists: IfExists,
    /// The file name template (FR-EXP-04).
    pub template: String,
    /// The app data directory: where the library is read from (for the
    /// pick), and where state goes when the scan folder is read-only.
    pub data_dir: Option<PathBuf>,
}

impl ConvertOptions {
    pub fn new(scan_dir: impl Into<PathBuf>, out_dir: impl Into<PathBuf>) -> Self {
        Self {
            scan_dir: scan_dir.into(),
            variant: None,
            film: None,
            flat: None,
            steps: Vec::new(),
            out_dir: out_dir.into(),
            levels: None,
            clip: None,
            space: OutputSpace::Srgb,
            format: OutputFormat::Tiff,
            jpeg_quality: 92,
            compression: TiffCompression::Deflate,
            size: OutputSize::Full,
            base: None,
            base_region: None,
            bw_source: None,
            lab_config: LabConfig::default(),
            convention: StepConvention::default(),
            save: false,
            outlier_rejection: true,
            crop: None,
            rotate: Vec::new(),
            straighten: Vec::new(),
            perspective: None,
            k1: None,
            mirrored: false,
            print: None,
            if_exists: IfExists::KeepBoth,
            template: halid_core::model::DEFAULT_TEMPLATE.into(),
            data_dir: halid_io::dirs::data_dir(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct FrameReport {
    pub id: String,
    pub file: String,
    pub readout: String,
    pub skipped: bool,
    pub levels: Option<Levels>,
    pub output: Option<PathBuf>,
    pub seconds: f64,
}

#[derive(Clone, Debug)]
pub struct ConvertReport {
    pub scan: ScanFile,
    /// The variant as rendered (and saved, with `save`).
    pub variant: Variant,
    pub roll_levels: Option<Levels>,
    pub warnings: Vec<String>,
    pub frames: Vec<FrameReport>,
    /// The files written with `save`.
    pub saved: Vec<PathBuf>,
    pub seconds: f64,
}

/// Per-frame analysis state (proxy based).
struct Analysis {
    frame: FrameAnalysis,
    /// Eyedropper sample, for the `--base-region` frame only.
    region_sample: Option<[f32; 3]>,
}

fn decode(path: &Path, size: Resolution) -> Result<halid_raw::Decoded> {
    let opts = match size {
        Resolution::Proxy => DecodeOptions::proxy(),
        Resolution::Full => DecodeOptions::full(),
    };
    halid_raw::decode_file(path, &opts).with_context(|| format!("decoding {}", path.display()))
}

/// What `convert` works on.
struct State {
    store: ScanStore,
    scan: ScanFile,
    /// The variant it renders, with the command-line overrides applied.
    variant: Variant,
    /// The scan's other variants, when the frame list had to be renumbered:
    /// they follow it, and are saved with it.
    others: Vec<Variant>,
}

/// Load the folder's state, migrating an M0 folder (§9.6), or start a fresh
/// one; reconcile it with the files on disk; choose the variant; and apply
/// the command-line overrides to it.
/// Stage 3's optics: the scan's, with --k1 and --mirrored instead of its
/// setup's.
fn scan_optics(opts: &ConvertOptions, file: &ScanFile) -> ScanOptics {
    let own = file.scan.optics(file.roll.format);
    ScanOptics { k1: opts.k1.unwrap_or(own.k1), mirrored: own.mirrored || opts.mirrored, ..own }
}

fn load_state(opts: &ConvertOptions, files: &[PathBuf], warnings: &mut Vec<String>, log: &(dyn Fn(&str) + Sync)) -> Result<State> {
    let names: Vec<String> = files.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    let store = ScanStore::new(&opts.scan_dir, opts.data_dir.as_deref());
    let mut ids = RandomIds;
    let loaded = store.load_scan(&mut ids)?;
    if let Some(from) = loaded.as_ref().and_then(|l| l.migrated_from.as_ref()) {
        log(&format!("migrated {} to schema v{} (kept as {})", from.display(), halid_core::model::SCHEMA_VERSION, halid_io::scan_store::V1_KEPT));
    }
    if let Some(l) = loaded.as_ref().filter(|l| l.restored) {
        warnings.push(restored(&l.path));
    }
    let mut scan = match loaded {
        Some(l) => l.file,
        None => {
            let name = opts.scan_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "roll".into());
            ScanFile::new(Scan::new(ScanId::generate(&mut ids), &names), RollMeta::new(RollId::generate(&mut ids), name))
        }
    };

    // The variant: --variant, else the roll's pick, else `default`.
    let variant_id = match &opts.variant {
        Some(id) => id.clone(),
        None => picked_variant(opts, &scan.scan.id, warnings).unwrap_or_else(VariantId::first),
    };
    let mut variant = match store.read_variant(&variant_id)? {
        Some(v) => {
            warnings.extend(v.restored.map(|f| restored(&f)));
            v.value
        }
        None if variant_id == VariantId::first() => {
            let film = scan.roll.stock.as_ref().map(|s| s.process.film_type()).unwrap_or_default();
            Variant::new(VariantMeta { id: variant_id, name: "default".into(), film_type: film, bw_source: Default::default() }, &scan.scan)
        }
        None => {
            let known: Vec<String> = store.variant_ids()?.iter().map(|id| id.to_string()).collect();
            bail!("--variant: no variant '{variant_id}' in this scan (it has: {})", if known.is_empty() { "none".into() } else { known.join(", ") });
        }
    };

    let mut others = Vec::new();
    if !scan.scan.has_files(&names) {
        warnings.push(format!("{}: frame list differs from the folder; re-indexing (steps kept by file name)", store.state_dir().display()));
        let remap = scan.scan.reindex(&names);
        variant.remap(&remap);
        for id in store.variant_ids()?.into_iter().filter(|id| id != &variant.meta.id) {
            if let Some(other) = store.read_variant(&id)? {
                warnings.extend(other.restored.map(|f| restored(&f)));
                let mut other = other.value;
                other.remap(&remap);
                others.push(other);
            }
        }
    }
    variant.conform(&scan.scan);

    // Command-line overrides.
    if let Some(film) = opts.film {
        variant.meta.film_type = film;
    }
    if let Some(source) = opts.bw_source {
        variant.meta.bw_source = source;
    }
    if let Some(mode) = opts.levels {
        variant.levels.mode = mode;
    }
    if let Some(clip) = opts.clip {
        variant.levels.clip_low = clip.clip_low;
        variant.levels.clip_high = clip.clip_high;
    }
    if let Some(b) = opts.base {
        variant.base = BaseSettings { mode: BaseMode::Manual, rgb: Some(b), frame: None };
    }
    if let Some([x0, y0, x1, y1]) = opts.crop {
        for f in variant.frames.values_mut().filter(|f| f.geometry.corners.is_none_or(|c| c.origin != CornerOrigin::Placed)) {
            f.geometry.corners = Some(Geometry::placed_rect(x0, y0, x1, y1));
        }
    }
    let frame_id = |key: &str, flag: &str| -> Result<FrameId> {
        let i = scan.scan.find_frame(key).with_context(|| format!("{flag}: no frame '{key}' in this roll"))?;
        Ok(scan.scan.frames[i].id.clone())
    };
    // Clockwise as the output shows it, flipped or not.
    let mirrored = scan_optics(opts, &scan).mirrored;
    for (key, turns) in &opts.rotate {
        let id = frame_id(key, "--rotate")?;
        edit_mut(&mut variant, &id).geometry.set_shown_turns(*turns, mirrored);
    }
    for (key, degrees) in &opts.straighten {
        let id = frame_id(key, "--straighten")?;
        edit_mut(&mut variant, &id).geometry.set_shown_straighten(*degrees, mirrored);
    }
    for f in variant.frames.values_mut() {
        if let Some(p) = opts.perspective {
            f.geometry.perspective = p;
        }
    }
    let film = variant.meta.film_type;
    for spec in &opts.steps {
        let targets: Vec<FrameId> = if spec.frame == "*" { scan.scan.frame_ids().cloned().collect() } else { vec![frame_id(&spec.frame, "--steps")?] };
        for id in targets {
            let frame = edit_mut(&mut variant, &id);
            if film == FilmType::Bw && spec.values.iter().any(|(c, v)| c.is_color() && *v != 0) {
                warnings.push(format!("{id}: C/M/Y steps do nothing on B&W rolls (FR-LAB-13); ignored"));
            }
            let mut lab = spec.apply(frame.lab, &opts.convention);
            if film == FilmType::Bw {
                lab.c = 0;
                lab.m = 0;
                lab.y = 0;
            }
            frame.set_lab(lab);
        }
    }
    Ok(State { store, scan, variant, others })
}

/// A damaged file that came back from its `.bak` (NFR-REL-02).
fn restored(file: &Path) -> String {
    format!("{}: damaged; read from its .bak, the save before the last", file.display())
}

/// The scan's number in its roll, when the scan is in the library (the
/// template's `{scan}`); 1 otherwise.
fn scan_number(opts: &ConvertOptions, scan: &ScanId) -> u32 {
    let library = opts.data_dir.as_deref().and_then(|dir| halid_io::library_store::load_library(dir).ok()).map(|l| l.value);
    library.and_then(|l| l.rolls.iter().find_map(|r| r.scans.iter().position(|s| &s.id == scan))).map_or(1, |i| i as u32 + 1)
}

/// The variant of this scan that its roll's pick names, when the scan is in
/// the library (FR-VER-03).
fn picked_variant(opts: &ConvertOptions, scan: &ScanId, warnings: &mut Vec<String>) -> Option<VariantId> {
    let dir = opts.data_dir.as_deref()?;
    match halid_io::library_store::load_library(dir) {
        Ok(library) => {
            warnings.extend(library.restored.map(|f| restored(&f)));
            library.value.picked_variant(scan).cloned()
        }
        Err(e) => {
            warnings.push(format!("library not read, using the default variant: {e}"));
            None
        }
    }
}

/// A frame's settings. [`Variant::conform`] gave every scan frame one.
fn edit<'a>(variant: &'a Variant, id: &FrameId) -> &'a FrameEdit {
    variant.frame(id).expect("the variant was conformed to the scan")
}

fn edit_mut<'a>(variant: &'a mut Variant, id: &FrameId) -> &'a mut FrameEdit {
    variant.frame_mut(id).expect("the variant was conformed to the scan")
}

/// Each frame's file name without its extension, by the template: `None`
/// for a skipped frame. `{n}` counts the frames exported.
fn file_names(opts: &ConvertOptions, scan_file: &ScanFile, variant: &Variant) -> Result<Vec<Option<String>>> {
    use halid_state::template::{without_clashes, Naming, Template};
    let template = Template::parse(&opts.template).map_err(|e| anyhow::anyhow!("--template: {e}"))?;
    let scan = &scan_file.scan;
    let number = scan_number(opts, &scan.id);
    let mut n = 0;
    let mut named = Vec::new();
    for f in &scan.frames {
        if edit(variant, &f.id).is_skipped() {
            continue;
        }
        n += 1;
        let naming = Naming {
            roll: scan_file.roll.name.clone(),
            stock: scan_file.roll.stock.as_ref().map(|s| s.name.clone()),
            scan: number,
            variant: variant.meta.name.clone(),
            frame: f.index,
            n,
            shot_date: scan_file.roll.shot.start,
            scan_date: scan.scan_date,
            file: f.file.clone(),
        };
        named.push((f.id.clone(), template.render(&naming).map_err(|e| anyhow::anyhow!("--template: frame {}: {e}", f.id))?));
    }
    let (ids, names): (Vec<_>, Vec<_>) = named.into_iter().unzip();
    let names: std::collections::HashMap<_, _> = ids.into_iter().zip(without_clashes(names)).collect();
    Ok(scan.frames.iter().map(|f| names.get(&f.id).cloned()).collect())
}

/// Convert a scan. Progress lines go to `log`.
pub fn convert(opts: &ConvertOptions, log: &(dyn Fn(&str) + Sync)) -> Result<ConvertReport> {
    let t0 = Instant::now();
    let mut warnings = Vec::new();
    let files = folder::list_raw_files(&opts.scan_dir, opts.flat.as_deref())
        .with_context(|| format!("reading roll folder {}", opts.scan_dir.display()))?;
    if files.is_empty() {
        bail!("no RAW files ({}) in {}", folder::RAW_EXTENSIONS.join(", "), opts.scan_dir.display());
    }
    let State { store, scan: scan_file, mut variant, others } = load_state(opts, &files, &mut warnings, log)?;
    let scan = &scan_file.scan;
    let optics = scan_optics(opts, &scan_file);
    let film = variant.meta.film_type;
    log(&format!(
        "roll '{}', variant '{}': {} frames, film {:?}, levels {:?}",
        scan_file.roll.name,
        variant.meta.id,
        files.len(),
        film,
        variant.levels.mode
    ));

    // Flat-field (optional, FR-IMP-06).
    let flat = match &opts.flat {
        Some(path) => {
            let flat = analysis::load_flat(path)?;
            let peak = flat.field.stats.peak.iter().copied().fold(0.0, f32::max);
            log(&format!("flat-field: {} ({} {}, peak {:.0}% of full scale)", path.display(), flat.meta.make, flat.meta.model, 100.0 * peak));
            Some(flat)
        }
        None => {
            let msg = "no flat-field frame: continuing without flat-field correction. Vignetting and uneven light \
                       will read as thinner film at the edges; levels statistics mask the edge falloff (FR-LVL-05). \
                       See \"How to shoot a flat-field frame\" (SPEC §4).";
            log(&format!("notice: {msg}"));
            warnings.push(msg.to_string());
            None
        }
    };

    // Analysis pass on proxies.
    let skipped = variant.skipped(scan);
    let geometries: Vec<_> = scan.frames.iter().map(|f| edit(&variant, &f.id).geometry.clone()).collect();
    let prior = Prior::of(optics);
    let region_frame = match &opts.base_region {
        Some(r) => Some(scan.find_frame(&r.frame).with_context(|| format!("--base-region: no frame '{}' in this roll", r.frame))?),
        None => None,
    };
    let analyse = |(i, path): (usize, &PathBuf)| -> Result<Analysis> {
        let (proxy, meta) = analysis::decode(path, flat.as_ref()).with_context(|| format!("decoding {}", path.display()))?;
        let region_sample = match (&opts.base_region, region_frame) {
            (Some(r), Some(f)) if f == i => {
                let s = proxy.scale;
                let scaled = |v: usize| (v as f32 * s).round() as usize;
                let rect = halid_core::PixelRect::new(scaled(r.rect.x), scaled(r.rect.y), scaled(r.rect.w).max(1), scaled(r.rect.h).max(1));
                Some(halid_core::base::sample_region(&proxy.image, Some(&proxy.clipped), rect).context("--base-region: no unclipped pixels in the region")?)
            }
            _ => None,
        };
        Ok(Analysis { frame: FrameAnalysis::of(&proxy, meta, &geometries[i], prior), region_sample })
    };
    let indexed: Vec<(usize, &PathBuf)> = files.iter().enumerate().collect();
    // The first frame alone tells us the sensor size.
    let mut analyses: Vec<Analysis> = vec![analyse(indexed[0])?];
    let concurrency = analysis_concurrency(analyses[0].frame.meta.width * analyses[0].frame.meta.height);
    for chunk in indexed[1..].chunks(concurrency) {
        let done: Vec<Result<Analysis>> = chunk.par_iter().map(|&x| analyse(x)).collect();
        for a in done {
            analyses.push(a?);
        }
    }

    if let Some(flat) = &flat {
        for w in halid_core::flatfield::validate_flat(&flat.field, &flat.meta.source_info(), &analyses[0].frame.meta.source_info()) {
            log(&format!("warning: {w}"));
            warnings.push(w.to_string());
        }
    }
    for a in &analyses {
        let m = &a.frame.meta;
        for n in &m.notes {
            warnings.push(format!("{} {}: {n}", m.make, m.model));
        }
    }

    // The roll's second look (FR-GEO-01): the frames detection wasn't sure
    // of, found again with the frame size the others agree on.
    let detections: Vec<_> = analyses.iter().map(|a| Some(&a.frame.detection)).collect();
    if let Some((again, frames)) = analysis::second_look(&detections, prior) {
        let found: Vec<(usize, Result<FrameAnalysis>)> = frames
            .par_iter()
            .map(|&i| {
                let mut frame = analyses[i].frame.clone();
                let detail = match frame.detail.take() {
                    Some(d) => Ok(d),
                    None => analysis::decode(&files[i], flat.as_ref()).map(|(p, _)| analysis::detail(&p)).with_context(|| format!("decoding {}", files[i].display())),
                };
                (i, detail.map(|d| {
                    frame.find_again(&d, &geometries[i], again);
                    frame
                }))
            })
            .collect();
        for (i, frame) in found {
            analyses[i].frame = frame?;
        }
    }
    // Frames without placed corners take the detected ones, as in the app.
    for (f, a) in scan.frames.iter().zip(&analyses) {
        let corners = a.frame.detection.corners;
        edit_mut(&mut variant, &f.id).geometry.take_detected(corners);
        let placed = edit(&variant, &f.id).geometry.corners.is_some_and(|c| c.origin == CornerOrigin::Placed);
        match corners {
            _ if placed => {}
            None => log(&format!("{} {}: no film found; the whole capture is used", f.id, f.file)),
            Some(c) if c.origin == CornerOrigin::Unsure => log(&format!("{} {}: frame found, but check its crop (detection wasn't sure)", f.id, f.file)),
            Some(_) => {}
        }
    }
    let geometries: Vec<_> = scan.frames.iter().map(|f| edit(&variant, &f.id).geometry.clone()).collect();

    // Film base: eyedropper (FR-CONV-03), else manual, else auto (FR-CONV-02).
    if let Some(sample) = analyses.iter().find_map(|a| a.region_sample) {
        variant.base = BaseSettings { mode: BaseMode::Manual, rgb: Some(sample), frame: None };
    } else if variant.base.mode == BaseMode::Auto || variant.base.rgb.is_none() {
        let samples: Vec<Option<[f32; 3]>> = analyses.iter().map(|a| a.frame.base_sample).collect();
        let base = analysis::roll_base(&samples, &skipped).context("could not sample a film base from any frame")?;
        variant.base = BaseSettings { mode: BaseMode::Auto, rgb: Some(base), frame: None };
    }
    let base = variant.base.rgb.expect("set above");
    log(&format!("film base ({:?}): [{:.4}, {:.4}, {:.4}]", variant.base.mode, base[0], base[1], base[2]));

    // Stages 3–5 on the analysis images, statistics, levels.
    let params = StatsParams {
        base,
        film,
        bw_source: variant.meta.bw_source,
        has_flat: flat.is_some(),
        clip: variant.levels.clip(),
        rejection: opts.outlier_rejection.then(OutlierRejection::default),
    };
    let stats: Vec<Option<FrameStats>> = analyses
        .par_iter()
        .zip(geometries.par_iter())
        .map(|(a, geometry)| Some(analysis::frame_stats(&a.frame.small, &a.frame.meta, Stage3::cropped(geometry, optics), &params)))
        .collect();
    let detailed = analysis::roll_levels(&stats, &skipped, &params);
    let levels_roll = detailed.as_ref().map(|d| d.levels);
    variant.levels.roll = levels_roll;
    if let Some(d) = &detailed {
        let lv = d.levels;
        log(&format!("roll levels: lo [{:.3}, {:.3}, {:.3}] hi [{:.3}, {:.3}, {:.3}]", lv.lo[0], lv.lo[1], lv.lo[2], lv.hi[0], lv.hi[1], lv.hi[2]));
        let ids = |idx: &[usize]| idx.iter().map(|&i| scan.frames[i].id.as_str()).collect::<Vec<_>>().join(", ");
        if !d.excluded_low.is_empty() {
            log(&format!("roll levels: black point ignores outlier frame(s) {} (still rendered with the roll levels)", ids(&d.excluded_low)));
        }
        if !d.excluded_high.is_empty() {
            log(&format!("roll levels: white point ignores outlier frame(s) {} (still rendered with the roll levels)", ids(&d.excluded_high)));
        }
    }

    // Export.
    std::fs::create_dir_all(&opts.out_dir).with_context(|| format!("creating {}", opts.out_dir.display()))?;
    let output = OutputSpec {
        format: match opts.format {
            OutputFormat::Tiff => ExportFormat::Tiff16,
            OutputFormat::Jpeg => ExportFormat::Jpeg,
        },
        compression: opts.compression,
        quality: opts.jpeg_quality,
        space: opts.space,
        long_edge: None,
    };
    let mut reports = Vec::with_capacity(files.len());
    let names = file_names(opts, &scan_file, &variant)?;
    for (i, path) in files.iter().enumerate() {
        let tf = Instant::now();
        let frame = &scan.frames[i];
        let fe = edit(&variant, &frame.id);
        let mut report = FrameReport {
            id: frame.id.to_string(),
            file: frame.file.clone(),
            readout: opts.convention.read(fe.lab).readout(film),
            skipped: fe.is_skipped(),
            levels: None,
            output: None,
            seconds: 0.0,
        };
        if fe.is_skipped() {
            log(&format!("{} {}: skipped", frame.id, frame.file));
            reports.push(report);
            continue;
        }
        let auto_frame = stats[i].as_ref().and_then(|s| frame_levels(s, variant.levels.clip()));
        let mut settings = variant
            .conversion_settings(&frame.id, auto_frame, opts.lab_config, optics)
            .with_context(|| format!("{}: no levels could be computed", frame.id))?;
        if let Some(print) = opts.print {
            settings.print = print;
        }
        report.levels = Some(settings.levels);

        let res = match opts.size {
            OutputSize::Full => Resolution::Full,
            OutputSize::Proxy => Resolution::Proxy,
        };
        let mut d = decode(path, res)?;
        if let Some(flat) = &flat {
            d.frame.apply_flat(&flat.field);
        }
        let luma = d.info.luma_weights();
        let stage3 = Stage3::cropped(&settings.geometry, settings.optics);
        let prepared = d.frame.into_prepared(&PrepareParams { stage3, base: settings.base, film, bw_source: settings.bw_source, luma });
        let (w, h) = prepared.density.dims();
        let name = names[i].as_deref().expect("every frame that isn't skipped is named");
        let out = opts.out_dir.join(format!("{name}.{}", output.format.extension()));
        // The app's writer (§9.5): stages 6–10 strip by strip into the
        // encoder, greyscale for B&W, placed as --if-exists says.
        let placed = halid_engine::export::write_frame(&prepared, &settings, &d.info.cam_to_rec2020(), &output, frame.index, &out, opts.if_exists, &AtomicBool::new(false))
            .with_context(|| format!("writing {}", out.display()))?;
        let (out, note) = match placed {
            Placed::Written(p) => (p, ""),
            Placed::KeptBoth(p) => (p, " (a file was there: both kept)"),
            Placed::Replaced(p) => (p, " (replaced the file there)"),
            Placed::Skipped(p) => (p, " (skipped: a file is there)"),
        };
        report.seconds = tf.elapsed().as_secs_f64();
        log(&format!("{} {} [{}] → {}{note} ({}x{}, {:.2}s)", frame.id, frame.file, report.readout, out.display(), w, h, report.seconds));
        report.output = Some(out);
        reports.push(report);
    }

    // The variants first, then scan.json, whose frame list they match.
    let mut saved = Vec::new();
    if opts.save {
        for v in std::iter::once(&variant).chain(&others) {
            saved.push(store.save_variant(v)?);
        }
        saved.push(store.save_scan(&scan_file)?);
        for p in &saved {
            log(&format!("saved {}", p.display()));
        }
    }
    Ok(ConvertReport { scan: scan_file, variant, roll_levels: levels_roll, warnings, frames: reports, saved, seconds: t0.elapsed().as_secs_f64() })
}
