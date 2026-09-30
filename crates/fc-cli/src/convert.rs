//! Headless roll conversion: the M0 exit criterion.
//!
//! ```text
//! 1. list RAW files, load <roll>/.filmconv/roll.json if present
//! 2. flat-field: decode, low-pass, validate (FR-LENS-01/03); optional
//! 3. analysis on proxies: decode → flat → sample base (uncropped)
//! 4. roll base = per-channel median of the frame samples (FR-CONV-02)
//! 5. stages 3–5 on ~1024 px analysis images → masked stats → roll levels
//! 6. export each non-skipped frame: decode (full or proxy) → stages 2–10
//! 7. optionally save roll.json (atomic)
//! ```
//!
//! SPEC: FR-EXP-03 makes *accepted* frames the default export scope. Frames
//! can't be accepted headlessly, so `fc-cli convert` exports every frame that
//! isn't skipped. Output files are named `<RAW stem>.tif|.jpg`; filename
//! templates (FR-EXP-04) come with the export milestone (M3).

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{bail, Context, Result};
use fc_core::base::AutoBaseOptions;
use fc_core::model::{BaseMode, LevelsMode};
use fc_core::levels::OutlierRejection;
use fc_core::pipeline::{frame_levels, roll_levels_detailed};
use fc_core::{
    render, BwSource, ClipFractions, FilmType, FlatField, FlatFieldParams, FrameStats, LabConfig, Levels, LinearFrame, OutputSpace,
    PrepareParams, Roll,
};
use fc_io::{Overwrite, TiffCompression};
use fc_raw::{DecodeOptions, RawInfo, Resolution};
use rayon::prelude::*;

use crate::rolldir;
use crate::steps::StepSpec;

/// Long edge of the analysis proxy used for statistics (the grid-tile
/// proxy size, §9.4).
pub const ANALYSIS_LONG_EDGE: usize = 1024;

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
    pub rect: fc_core::PixelRect,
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
        Ok(BaseRegion { frame: frame.trim().to_string(), rect: fc_core::PixelRect::new(v[0], v[1], v[2], v[3]) })
    }
}

#[derive(Clone, Debug)]
pub struct ConvertOptions {
    pub roll_dir: PathBuf,
    /// `None`: keep the film type from roll.json, else C-41.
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
    /// B&W source channel (FR-CONV-05).
    pub bw_source: BwSource,
    pub lab_config: LabConfig,
    pub save_roll: bool,
    /// Leave outlier frames out of the roll-level statistics (prototype;
    /// see [`OutlierRejection`]). `false` gives plain FR-LVL-01 pooling.
    pub outlier_rejection: bool,
    /// Crop rectangle `[x0, y0, x1, y1]` in full-resolution source pixels,
    /// set as the quad of every frame that has none (manual crop,
    /// FR-GEO-02, until frame detection lands).
    pub crop: Option<[f32; 4]>,
    /// Quarter turns clockwise per frame key (FR-GEO-03).
    pub rotate: Vec<(String, i32)>,
    /// Print-curve override for tuning experiments; `None` = the look's.
    pub print: Option<fc_core::PrintCurve>,
    pub overwrite: bool,
    /// Fallback location for roll.json when the roll folder is read-only.
    pub data_dir: Option<PathBuf>,
}

impl ConvertOptions {
    pub fn new(roll_dir: impl Into<PathBuf>, out_dir: impl Into<PathBuf>) -> Self {
        Self {
            roll_dir: roll_dir.into(),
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
            bw_source: BwSource::Luminance,
            lab_config: LabConfig::default(),
            save_roll: false,
            outlier_rejection: true,
            crop: None,
            rotate: Vec::new(),
            print: None,
            overwrite: false,
            data_dir: fc_io::roll_store::default_data_dir(),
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
    pub roll: Roll,
    pub roll_levels: Option<Levels>,
    pub warnings: Vec<String>,
    pub frames: Vec<FrameReport>,
    pub roll_json: Option<PathBuf>,
    pub seconds: f64,
}

/// Per-frame analysis state (proxy based).
struct Analysis {
    info: RawInfo,
    /// ~1024 px, flat-fielded, uncropped.
    small: LinearFrame,
    base_sample: Option<[f32; 3]>,
    /// Eyedropper sample, for the `--base-region` frame only.
    region_sample: Option<[f32; 3]>,
}

fn decode(path: &Path, size: Resolution) -> Result<fc_raw::Decoded> {
    let opts = match size {
        Resolution::Proxy => DecodeOptions::proxy(),
        Resolution::Full => DecodeOptions::full(),
    };
    fc_raw::decode_file(path, &opts).with_context(|| format!("decoding {}", path.display()))
}

/// Output file stems, one per frame: the RAW's stem, unless two frames share
/// it (`DSC_0001.NEF` and `DSC_0001.DNG`), in which case each of those gets
/// its original extension (`DSC_0001_NEF`), and as a last resort the frame
/// id. Compared case-insensitively, as on macOS and Windows file systems.
pub fn output_stems(file_names: &[String], ids: &[String]) -> Vec<String> {
    use std::collections::HashMap;
    let stem = |f: &String| Path::new(f).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| f.clone());
    let count = |names: &[String]| {
        let mut m: HashMap<String, usize> = HashMap::new();
        names.iter().for_each(|n| *m.entry(n.to_lowercase()).or_default() += 1);
        m
    };
    let mut stems: Vec<String> = file_names.iter().map(stem).collect();
    let counts = count(&stems);
    for (s, f) in stems.iter_mut().zip(file_names) {
        if counts[&s.to_lowercase()] > 1 {
            if let Some(ext) = Path::new(f).extension() {
                *s = format!("{s}_{}", ext.to_string_lossy());
            }
        }
    }
    let counts = count(&stems);
    for (s, id) in stems.iter_mut().zip(ids) {
        if counts[&s.to_lowercase()] > 1 {
            *s = format!("{s}_{id}");
        }
    }
    stems
}

/// Build the roll model: roll.json if present (reconciled against the files
/// on disk), else a fresh roll.
fn load_roll(opts: &ConvertOptions, files: &[PathBuf], warnings: &mut Vec<String>) -> Result<Roll> {
    let names: Vec<String> = files.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    let roll_name = opts.roll_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "roll".into());
    let loaded = fc_io::roll_store::load(&opts.roll_dir, opts.data_dir.as_deref())?;
    let mut roll = match loaded {
        Some((mut saved, path)) => {
            let saved_names: Vec<&str> = saved.frames.iter().map(|f| f.file.as_str()).collect();
            if saved_names != names.iter().map(String::as_str).collect::<Vec<_>>() {
                warnings.push(format!("{}: frame list differs from the folder; re-indexing (steps kept by file name)", path.display()));
                let mut fresh = Roll::new(saved.info.name.clone(), saved.info.film_type, &names);
                for f in &mut fresh.frames {
                    if let Some(old) = saved.frames.iter().find(|o| o.file == f.file) {
                        let (id, index) = (f.id.clone(), f.index);
                        *f = old.clone();
                        f.id = id;
                        f.index = index;
                    }
                }
                fresh.info = saved.info.clone();
                fresh.base = saved.base;
                fresh.levels = saved.levels;
                saved = fresh;
            }
            saved
        }
        None => Roll::new(roll_name, opts.film.unwrap_or_default(), &names),
    };
    if let Some(film) = opts.film {
        roll.info.film_type = film;
    }
    if let Some(mode) = opts.levels {
        roll.levels.mode = mode;
    }
    if let Some(clip) = opts.clip {
        roll.levels.clip_low = clip.clip_low;
        roll.levels.clip_high = clip.clip_high;
    }
    if let Some(b) = opts.base {
        roll.base.mode = BaseMode::Manual;
        roll.base.rgb = Some(b);
    }
    if let Some([x0, y0, x1, y1]) = opts.crop {
        for f in roll.frames.iter_mut().filter(|f| f.geometry.quad.is_none()) {
            f.geometry.quad = Some([[x0, y0], [x1, y0], [x1, y1], [x0, y1]]);
        }
    }
    for (key, turns) in &opts.rotate {
        let i = roll.find_frame(key).with_context(|| format!("--rotate: no frame '{key}' in this roll"))?;
        roll.frames[i].geometry.rotate90 = *turns;
    }
    let film = roll.info.film_type;
    for spec in &opts.steps {
        let targets: Vec<usize> = if spec.frame == "*" {
            (0..roll.frames.len()).collect()
        } else {
            vec![roll.find_frame(&spec.frame).with_context(|| format!("--steps: no frame '{}' in this roll", spec.frame))?]
        };
        for i in targets {
            let frame = &mut roll.frames[i];
            if film == FilmType::Bw && spec.values.iter().any(|(c, v)| c.is_color() && *v != 0) {
                warnings.push(format!("{}: C/M/Y steps do nothing on B&W rolls (FR-LAB-13); ignored", frame.id));
            }
            let mut lab = spec.apply(frame.lab);
            if film == FilmType::Bw {
                lab.c = 0;
                lab.m = 0;
                lab.y = 0;
            }
            frame.set_lab(lab);
        }
    }
    Ok(roll)
}

/// Convert a roll. Progress lines go to `log`.
pub fn convert(opts: &ConvertOptions, log: &(dyn Fn(&str) + Sync)) -> Result<ConvertReport> {
    let t0 = Instant::now();
    let mut warnings = Vec::new();
    let files = rolldir::list_raw_files(&opts.roll_dir, opts.flat.as_deref())
        .with_context(|| format!("reading roll folder {}", opts.roll_dir.display()))?;
    if files.is_empty() {
        bail!("no RAW files ({}) in {}", rolldir::RAW_EXTENSIONS.join(", "), opts.roll_dir.display());
    }
    let mut roll = load_roll(opts, &files, &mut warnings)?;
    let film = roll.info.film_type;
    log(&format!("roll '{}': {} frames, film {:?}, levels {:?}", roll.info.name, files.len(), film, roll.levels.mode));

    // Flat-field (optional, FR-IMP-06).
    let flat = match &opts.flat {
        Some(path) => {
            let d = decode(path, Resolution::Proxy)?;
            let ff = FlatField::from_linear(&d.frame.image, Some(&d.frame.clipped), (d.info.width, d.info.height), FlatFieldParams::default())
                .with_context(|| format!("flat-field {}", path.display()))?;
            log(&format!("flat-field: {} ({} {}, peak {:.0}% of full scale)", path.display(), d.info.make, d.info.model, 100.0 * ff.stats.peak.iter().copied().fold(0.0, f32::max)));
            Some((ff, d.info))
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
    let skipped: Vec<bool> = roll.frames.iter().map(|f| f.is_skipped()).collect();
    let geometries: Vec<_> = roll.frames.iter().map(|f| f.geometry.clone()).collect();
    let region_frame = match &opts.base_region {
        Some(r) => Some(roll.find_frame(&r.frame).with_context(|| format!("--base-region: no frame '{}' in this roll", r.frame))?),
        None => None,
    };
    let analyse = |(i, path): (usize, &PathBuf)| -> Result<Analysis> {
            let mut d = decode(path, Resolution::Proxy)?;
            if let Some((ff, _)) = &flat {
                d.frame.apply_flat(ff);
            }
            let base_sample = if skipped[i] { None } else { d.frame.sample_base(&geometries[i], AutoBaseOptions::default()) };
            let region_sample = match (&opts.base_region, region_frame) {
                (Some(r), Some(f)) if f == i => {
                    let s = d.frame.scale;
                    let scaled = |v: usize| (v as f32 * s).round() as usize;
                    let rect = fc_core::PixelRect::new(scaled(r.rect.x), scaled(r.rect.y), scaled(r.rect.w).max(1), scaled(r.rect.h).max(1));
                    Some(fc_core::base::sample_region(&d.frame.image, Some(&d.frame.clipped), rect).context("--base-region: no unclipped pixels in the region")?)
                }
                _ => None,
            };
            let small = d.frame.downsample(ANALYSIS_LONG_EDGE);
            Ok(Analysis { info: d.info, small, base_sample, region_sample })
    };
    let indexed: Vec<(usize, &PathBuf)> = files.iter().enumerate().collect();
    // The first frame alone tells us the sensor size.
    let mut analyses: Vec<Analysis> = vec![analyse(indexed[0])?];
    let concurrency = analysis_concurrency(analyses[0].info.width * analyses[0].info.height);
    for chunk in indexed[1..].chunks(concurrency) {
        let done: Vec<Result<Analysis>> = chunk.par_iter().map(|&x| analyse(x)).collect();
        for a in done {
            analyses.push(a?);
        }
    }

    if let Some((ff, flat_info)) = &flat {
        for w in fc_core::flatfield::validate_flat(ff, &flat_info.source_info(), &analyses[0].info.source_info()) {
            log(&format!("warning: {w}"));
            warnings.push(w.to_string());
        }
    }
    for a in &analyses {
        for n in &a.info.notes {
            warnings.push(format!("{} {}: {n}", a.info.make, a.info.model));
        }
    }
    for f in &roll.frames {
        for w in f.geometry.warnings() {
            warnings.push(format!("{}: {w}", f.id));
        }
    }

    // Roll base: eyedropper (FR-CONV-03), else manual, else auto (FR-CONV-02).
    if let Some(sample) = analyses.iter().find_map(|a| a.region_sample) {
        roll.base = fc_core::model::BaseSettings { mode: BaseMode::Manual, rgb: Some(sample) };
    } else if roll.base.mode == BaseMode::Auto || roll.base.rgb.is_none() {
        let samples: Vec<[f32; 3]> = analyses.iter().filter_map(|a| a.base_sample).collect();
        let base = fc_core::base::roll_base(&samples).context("could not sample a film base from any frame")?;
        roll.base = fc_core::model::BaseSettings { mode: BaseMode::Auto, rgb: Some(base) };
    }
    let base = roll.base.rgb.expect("set above");
    log(&format!("film base ({:?}): [{:.4}, {:.4}, {:.4}]", roll.base.mode, base[0], base[1], base[2]));

    // Stages 3–5 on the analysis images, statistics, levels.
    let has_flat = flat.is_some();
    let stats: Vec<Option<FrameStats>> = analyses
        .par_iter()
        .zip(roll.frames.par_iter())
        .map(|(a, f)| {
            let p = a.small.prepare(&PrepareParams {
                geometry: &f.geometry,
                base,
                film,
                bw_source: opts.bw_source,
                luma: a.info.luma_weights(),
            });
            Some(p.stats(has_flat))
        })
        .collect();
    let rejection = opts.outlier_rejection.then(OutlierRejection::default);
    let detailed = roll_levels_detailed(&roll, &stats, rejection);
    let levels_roll = detailed.as_ref().map(|d| d.levels);
    roll.levels.roll = levels_roll;
    if let Some(d) = &detailed {
        let lv = d.levels;
        log(&format!("roll levels: lo [{:.3}, {:.3}, {:.3}] hi [{:.3}, {:.3}, {:.3}]", lv.lo[0], lv.lo[1], lv.lo[2], lv.hi[0], lv.hi[1], lv.hi[2]));
        let ids = |idx: &[usize]| idx.iter().map(|&i| roll.frames[i].id.as_str()).collect::<Vec<_>>().join(", ");
        if !d.excluded_low.is_empty() {
            log(&format!("roll levels: black point ignores outlier frame(s) {} (still rendered with the roll levels)", ids(&d.excluded_low)));
        }
        if !d.excluded_high.is_empty() {
            log(&format!("roll levels: white point ignores outlier frame(s) {} (still rendered with the roll levels)", ids(&d.excluded_high)));
        }
    }

    // Export.
    std::fs::create_dir_all(&opts.out_dir).with_context(|| format!("creating {}", opts.out_dir.display()))?;
    let icc = fc_io::icc::icc_bytes(opts.space)?;
    let overwrite = if opts.overwrite { Overwrite::Replace } else { Overwrite::Refuse };
    let mut reports = Vec::with_capacity(files.len());
    let names: Vec<String> = roll.frames.iter().map(|f| f.file.clone()).collect();
    let ids: Vec<String> = roll.frames.iter().map(|f| f.id.clone()).collect();
    let stems = output_stems(&names, &ids);
    for (i, path) in files.iter().enumerate() {
        let tf = Instant::now();
        let frame = &roll.frames[i];
        let mut report = FrameReport {
            id: frame.id.clone(),
            file: frame.file.clone(),
            readout: frame.lab.readout(film),
            skipped: frame.is_skipped(),
            levels: None,
            output: None,
            seconds: 0.0,
        };
        if frame.is_skipped() {
            log(&format!("{} {}: skipped", frame.id, frame.file));
            reports.push(report);
            continue;
        }
        let auto_frame = stats[i].as_ref().and_then(|s| frame_levels(s, roll.levels.clip()));
        let mut settings = roll
            .conversion_settings(i, auto_frame, opts.lab_config)
            .with_context(|| format!("{}: no levels could be computed", frame.id))?;
        settings.bw_source = opts.bw_source;
        if let Some(print) = opts.print {
            settings.print = print;
        }
        report.levels = Some(settings.levels);

        let res = match opts.size {
            OutputSize::Full => Resolution::Full,
            OutputSize::Proxy => Resolution::Proxy,
        };
        let mut d = decode(path, res)?;
        if let Some((ff, _)) = &flat {
            d.frame.apply_flat(ff);
        }
        let luma = d.info.luma_weights();
        let prepared = d.frame.into_prepared(&PrepareParams { geometry: &settings.geometry, base: settings.base, film, bw_source: settings.bw_source, luma });
        let lut = settings.lut();
        let xf = settings.output_transform(&d.info.cam_to_rec2020(), opts.space);
        let (w, h) = prepared.density.dims();
        let stem = &stems[i];
        let out = match opts.format {
            OutputFormat::Tiff => {
                let out = opts.out_dir.join(format!("{stem}.tif"));
                // Stages 6–10 run strip by strip inside the encoder.
                fc_io::image_io::write_tiff16_with(&out, w as u32, h as u32, Some(&icc), opts.compression, overwrite, |row0, strip| {
                    render::render_rows_u16(&prepared.density, &lut, &xf, row0, strip)
                })
                .with_context(|| format!("writing {}", out.display()))?;
                out
            }
            OutputFormat::Jpeg => {
                let out = opts.out_dir.join(format!("{stem}.jpg"));
                let rgb = render::render_u8(&prepared.density, &lut, &xf, frame.index);
                drop(prepared);
                fc_io::write_jpeg(&out, w as u32, h as u32, &rgb, opts.jpeg_quality, Some(&icc), overwrite)
                    .with_context(|| format!("writing {}", out.display()))?;
                out
            }
        };
        report.seconds = tf.elapsed().as_secs_f64();
        log(&format!("{} {} [{}] → {} ({}x{}, {:.2}s)", frame.id, frame.file, report.readout, out.display(), w, h, report.seconds));
        report.output = Some(out);
        reports.push(report);
    }

    let roll_json = if opts.save_roll {
        let p = fc_io::roll_store::save(&opts.roll_dir, opts.data_dir.as_deref(), &roll)?;
        log(&format!("saved {}", p.display()));
        Some(p)
    } else {
        None
    };
    Ok(ConvertReport { roll, roll_levels: levels_roll, warnings, frames: reports, roll_json, seconds: t0.elapsed().as_secs_f64() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stems(files: &[&str]) -> Vec<String> {
        let names: Vec<String> = files.iter().map(|s| s.to_string()).collect();
        let ids: Vec<String> = (1..=files.len()).map(|i| fc_core::model::frame_id(i as u32)).collect();
        output_stems(&names, &ids)
    }

    #[test]
    fn output_names_never_collide() {
        assert_eq!(stems(&["DSC_0001.NEF", "DSC_0002.NEF"]), ["DSC_0001", "DSC_0002"]);
        assert_eq!(stems(&["DSC_0001.DNG", "DSC_0001.NEF", "DSC_0002.NEF"]), ["DSC_0001_DNG", "DSC_0001_NEF", "DSC_0002"]);
        // Case-insensitive, and a name that still collides gets the frame id.
        assert_eq!(stems(&["a.nef", "A.NEF.dng", "A_NEF.cr2", "a.dng"]), ["a_nef_f001", "A.NEF", "A_NEF_f003", "a_dng"]);
        let s = stems(&["x.nef", "X.nef", "x_nef.dng"]);
        let lower: std::collections::HashSet<String> = s.iter().map(|n| n.to_lowercase()).collect();
        assert_eq!(lower.len(), 3, "{s:?}");
    }
}
