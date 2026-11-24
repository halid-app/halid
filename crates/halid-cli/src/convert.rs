//! Headless roll conversion: the M0 exit criterion, through the app's own
//! engine and core (§9.3), so the CLI and the app share one set of rules.
//!
//! ```text
//! 1. the engine starts headless: the library read from the data
//!    directory (for the roll's pick), a config and a preview cache of its
//!    own, and nothing written but what --save asks for
//! 2. the folder: the library's scan, or imported, its state adopted (an
//!    M0 roll.json migrated); --flat, --k1 and --mirrored are its setup
//! 3. the variant opened: --variant, else the roll's pick, else `default`
//! 4. the flags as the app's commands: the export settings and step sizes
//!    as preferences and the variant's settings, all before the roll's
//!    analysis is waited for, so it's analysed once, with them; then each
//!    frame's corners, turns, straightening, perspective and steps, and the
//!    base eyedropper
//! 5. every frame that isn't skipped written by the app's export runner,
//!    named by the template (FR-EXP-04)
//! 6. --save: the scan's documents written (§9.6)
//! ```
//!
//! SPEC: FR-EXP-03 makes *accepted* frames the default export scope. Frames
//! can't be accepted headlessly, so `halid convert` exports every frame that
//! isn't skipped.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use halid_core::detect::Surface;
use halid_core::geometry::{CornerOrigin, Crop, Perspective};
use halid_core::model::{
    ExportFormat, FrameState, IfExists, LevelsMode, LibraryFile, RollEntry, RollId, RollMeta,
    ScanFile, ScanId, Variant, VariantId,
};
use halid_core::{
    BwSource, ClipFractions, FilmType, LabConfig, Levels, OutputSpace, StepConvention,
};
use halid_engine::{Dirs, Engine, Options, Saving, Tuning};
use halid_io::{folder, TiffCompression};
use halid_state::controls::{Control, ControlValue, Op};
use halid_state::export::{ExportBlock, ExportOffer, ExportScope};
use halid_state::jobs::{ExportFailure, FrameOutcome};
use halid_state::{
    Action, Command, CommandError, Direction, Doc, DocRef, Event, FileProblem, FrameView,
    ImportTarget, Outcome, Reply, Request, ScanSnapshot, SettingsChoice, SetupDraft, SetupPatch,
    ShellCommand, Thing,
};

use crate::steps::StepSpec;

/// How long the engine may take over its work, or between two of an
/// export's frames, before the run gives up.
const PATIENCE: Duration = Duration::from_secs(600);

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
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
        let v: Vec<usize> = rect
            .split(',')
            .map(|t| t.trim().parse::<usize>())
            .collect::<Result<_, _>>()
            .map_err(|_| "x,y,w,h must be integers")?;
        if v.len() != 4 || v[2] == 0 || v[3] == 0 {
            return Err("expected FRAME:x,y,w,h with w, h > 0".into());
        }
        Ok(BaseRegion {
            frame: frame.trim().to_string(),
            rect: halid_core::PixelRect::new(v[0], v[1], v[2], v[3]),
        })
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
    /// The flat-field frame: the scan's setup's, from now on.
    pub flat: Option<PathBuf>,
    pub steps: Vec<StepSpec>,
    pub out_dir: PathBuf,
    pub levels: Option<LevelsMode>,
    pub clip: Option<ClipFractions>,
    pub space: OutputSpace,
    pub format: ExportFormat,
    pub jpeg_quality: u8,
    pub compression: TiffCompression,
    pub size: OutputSize,
    /// The base eyedropper (FR-CONV-03): the base sampled from a region of
    /// one frame's rebate, in full-resolution source pixels (uncropped,
    /// before rotation).
    pub base_region: Option<BaseRegion>,
    /// B&W source channel (FR-CONV-05); `None` keeps the variant's.
    pub bw_source: Option<BwSource>,
    pub lab_config: LabConfig,
    /// How `--steps` and the readouts express steps (FR-LAB-05).
    pub convention: StepConvention,
    /// Save the scan's documents: `scan.json` and the variants that changed.
    pub save: bool,
    /// Leave outlier frames out of the roll-level statistics (see
    /// [`halid_core::levels::OutlierRejection`]). `false` gives plain
    /// FR-LVL-01 pooling. A tuning knob, never saved.
    pub outlier_rejection: bool,
    /// Crop rectangle `[x0, y0, x1, y1]` in full-resolution source pixels,
    /// placed as the corners of every frame that has none placed by hand
    /// (FR-GEO-01).
    pub crop: Option<[f32; 4]>,
    /// Quarter turns clockwise per frame key (FR-GEO-03).
    pub rotate: Vec<(String, i32)>,
    /// Straightening in degrees per frame key (FR-GEO-04).
    pub straighten: Vec<(String, f32)>,
    /// Every frame's perspective (FR-LENS-04); `None` keeps each frame's.
    pub perspective: Option<Perspective>,
    /// The lens's k1 (FR-LENS-05) in the scan's setup; `None` keeps its.
    pub k1: Option<f32>,
    /// The captures are mirror images of the film: the scan's setup says so
    /// (FR-GEO-03).
    pub mirrored: bool,
    /// Print-curve override for tuning experiments; `None` = the look's.
    /// Never saved.
    pub print: Option<halid_core::PrintCurve>,
    /// What to do with a file that's there (FR-EXP-04): never overwritten
    /// silently.
    pub if_exists: IfExists,
    /// The file name template (FR-EXP-04).
    pub template: String,
    /// The files carry the scanning camera's EXIF and the roll's details as
    /// XMP (FR-EXP-07).
    pub metadata: bool,
    /// The app data directory: where the library is read from (for the
    /// pick), and where state goes when the scan folder is read-only.
    /// `None` is a scratch one, so a caller reads the user's library only
    /// when it asks to: the binary passes the app's own.
    pub data_dir: Option<PathBuf>,
}

impl ConvertOptions {
    /// The folder and `--flat` as the app keeps paths: full, not from where
    /// the CLI runs. A scan keeps a flat-field in its folder by its path from
    /// the folder, which only full paths to both show (§9.6).
    fn with_full_paths(&self) -> Result<Self> {
        let full = |path: &Path, what: &str| {
            std::path::absolute(path).with_context(|| format!("{what} {}", path.display()))
        };
        Ok(Self {
            scan_dir: full(&self.scan_dir, "the folder")?,
            flat: self
                .flat
                .as_deref()
                .map(|f| full(f, "--flat"))
                .transpose()?,
            ..self.clone()
        })
    }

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
            format: ExportFormat::Tiff16,
            jpeg_quality: 92,
            compression: TiffCompression::Deflate,
            size: OutputSize::Full,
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
            metadata: true,
            data_dir: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FrameReport {
    pub id: String,
    pub file: String,
    pub readout: String,
    pub skipped: bool,
    /// The levels its preview rendered with.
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
    /// Every frame, in order.
    pub frames: Vec<FrameReport>,
    /// The files written with `save`.
    pub saved: Vec<PathBuf>,
    pub seconds: f64,
}

/// Convert a scan. Progress lines go to `log`; the engine's own go to the
/// `log` crate's logger.
pub fn convert(opts: &ConvertOptions, log: &(dyn Fn(&str) + Sync)) -> Result<ConvertReport> {
    let t0 = Instant::now();
    let opts = &opts.with_full_paths()?;
    let files = folder::list_raw_files(&opts.scan_dir, opts.flat.as_deref())
        .with_context(|| format!("reading roll folder {}", opts.scan_dir.display()))?;
    if files.is_empty() {
        bail!(
            "no RAW files ({}) in {}",
            folder::RAW_EXTENSIONS.join(", "),
            opts.scan_dir.display()
        );
    }
    let session = Session::start(opts)?;
    let mut run = Run {
        s: &session,
        opts,
        log,
        warnings: Vec::new(),
    };
    run.preferences()?;
    let scan = run.scan()?;
    let variant = run.open(&scan)?;
    run.setup(&scan)?;
    run.variant_settings(&scan, &variant)?;
    // The analysis the import or the opening asked for gives way to the
    // one with the setup and the variant's settings (§9.3): the roll is
    // analysed once, and the frames' edits find their detections.
    session.wait()?;
    run.frame_edits()?;
    run.base_region()?;
    session.wait()?;
    let open = session.open()?;
    run.describe(&open)?;
    let outputs = run.export(&open)?;

    let mut saved = Vec::new();
    if opts.save {
        saved = session.engine.save_scan(&scan).context("saving the scan")?;
        for p in &saved {
            log(&format!("saved {}", p.display()));
        }
    }
    let Some(Doc::Scan {
        file: scan_file, ..
    }) = session
        .engine
        .document(DocRef::Scan { scan: scan.clone() })?
    else {
        bail!("the scan is gone")
    };
    let Some(Doc::Variant {
        variant: saved_variant,
        ..
    }) = session.engine.document(DocRef::Variant {
        scan: scan.clone(),
        variant: variant.clone(),
    })?
    else {
        bail!("the variant is gone")
    };
    let film = saved_variant.meta.film_type;
    let frames = open
        .frames
        .iter()
        .map(|f| {
            let (output, seconds) = outputs
                .iter()
                .find(|o| o.frame == f.id)
                .map_or((None, 0.0), |o| (Some(o.path.clone()), o.seconds));
            FrameReport {
                id: f.id.to_string(),
                file: f.file.clone(),
                readout: f.steps.readout(film),
                skipped: f.edit.is_skipped(),
                levels: f.stats.as_ref().and_then(|s| s.levels),
                output,
                seconds,
            }
        })
        .collect();
    let roll_levels = saved_variant.levels.roll;
    Ok(ConvertReport {
        scan: *scan_file,
        variant: saved_variant,
        roll_levels,
        warnings: run.warnings,
        frames,
        saved,
        seconds: t0.elapsed().as_secs_f64(),
    })
}

/// A file an export wrote.
struct Output {
    frame: halid_core::model::FrameId,
    path: PathBuf,
    seconds: f64,
}

/// The engine, headless, and the events it has sent.
struct Session {
    engine: Engine,
    events: Arc<Events>,
    /// The data directory, held for `--save` ([`halid_io::dirs::hold`]).
    _held: Option<std::fs::File>,
    /// Its config and preview cache, its data directory too without one.
    _scratch: tempfile::TempDir,
}

#[derive(Default)]
struct Events {
    seen: Mutex<Vec<Event>>,
    came: Condvar,
}

impl Session {
    fn start(opts: &ConvertOptions) -> Result<Self> {
        let scratch = tempfile::tempdir().context("making a scratch folder")?;
        let mut dirs = Dirs::under(scratch.path());
        if let Some(data) = &opts.data_dir {
            dirs.data = data.clone();
        }
        // The app open on this library would write its own copy of the
        // scan over what --save writes: refused before any work.
        let held = match opts.save.then(|| halid_io::dirs::hold(&dirs.data)) {
            Some(Err(halid_io::StoreError::InUse { path })) => bail!(
                "Halid is open on this library ({}): quit it first, or it would write over what --save saves",
                path.display()
            ),
            held => held.transpose().context("holding the data directory")?,
        };
        let tuning = Tuning {
            print: opts.print,
            outlier_rejection: opts.outlier_rejection,
            draft: opts.size == OutputSize::Proxy,
        };
        let options = Options {
            saving: Saving::WhenAsked,
            tuning,
            ..Options::default()
        };
        let events = Arc::new(Events::default());
        let sink = events.clone();
        let engine = Engine::start_with(dirs, options, move |batch| {
            sink.seen.lock().unwrap().extend(batch.events);
            sink.came.notify_all();
        })
        .context("starting the engine")?;
        Ok(Self {
            engine,
            events,
            _held: held,
            _scratch: scratch,
        })
    }

    /// A command, and the core's answer to it.
    fn ask(&self, request: impl Into<Request>) -> Result<std::result::Result<Reply, CommandError>> {
        Ok(match self.engine.dispatch(request)?.outcome {
            Outcome::Ok(reply) => Ok(reply),
            Outcome::Error(e) => Err(e),
        })
    }

    /// A command the core must take.
    fn send(&self, request: impl Into<Request>) -> Result<Reply> {
        Ok(self.ask(request)??)
    }

    /// How many events have come.
    fn mark(&self) -> usize {
        self.events.seen.lock().unwrap().len()
    }

    /// The events that came after `mark`.
    fn since(&self, mark: usize) -> Vec<Event> {
        self.events.seen.lock().unwrap()[mark..].to_vec()
    }

    /// The library and the open scan, as the core has them now.
    fn snapshot(&self) -> Result<(Vec<RollEntry>, Option<ScanSnapshot>)> {
        let from = self.mark();
        self.send(Command::Snapshot)?;
        let events = self.since(from);
        let rolls = events.iter().rev().find_map(|e| {
            if let Event::Library { rolls, .. } = e {
                Some(rolls.clone())
            } else {
                None
            }
        });
        let open = events.iter().rev().find_map(|e| {
            if let Event::ScanOpened { snapshot } = e {
                Some(*snapshot.clone())
            } else {
                None
            }
        });
        Ok((rolls.context("the core sent no library")?, open))
    }

    fn open(&self) -> Result<ScanSnapshot> {
        self.snapshot()?.1.context("no scan is open")
    }

    /// Wait for the engine's work: the analysis, the renders.
    fn wait(&self) -> Result<()> {
        if !self.engine.wait_idle(PATIENCE)? {
            bail!(
                "the engine was still at work after {} minutes",
                PATIENCE.as_secs() / 60
            );
        }
        Ok(())
    }

    /// Wait for an event `pick` takes, at most [`PATIENCE`] after `from`'s
    /// events, giving up without one.
    fn next_event<T>(
        &self,
        from: &mut usize,
        mut pick: impl FnMut(&Event) -> Option<T>,
    ) -> Result<T> {
        let mut seen = self.events.seen.lock().unwrap();
        let until = Instant::now() + PATIENCE;
        loop {
            while *from < seen.len() {
                let e = &seen[*from];
                *from += 1;
                if let Some(t) = pick(e) {
                    return Ok(t);
                }
            }
            let left = until
                .checked_duration_since(Instant::now())
                .context("the export stopped moving")?;
            seen = self.events.came.wait_timeout(seen, left).unwrap().0;
        }
    }
}

/// One conversion's commands.
struct Run<'a> {
    s: &'a Session,
    opts: &'a ConvertOptions,
    log: &'a (dyn Fn(&str) + Sync),
    warnings: Vec<String>,
}

impl Run<'_> {
    fn warn(&mut self, warning: String) {
        (self.log)(&format!("warning: {warning}"));
        self.warnings.push(warning);
    }

    /// The step sizes, the convention and the export settings: the user's
    /// preferences in the app.
    fn preferences(&self) -> Result<()> {
        let o = self.opts;
        let out = std::path::absolute(&o.out_dir)
            .with_context(|| format!("--out {}", o.out_dir.display()))?;
        let set = [
            (
                Control::StepDensity,
                ControlValue::Number(o.lab_config.step_density),
            ),
            (
                Control::StepColor,
                ControlValue::Number(o.lab_config.step_color),
            ),
            (
                Control::InvertDensity,
                ControlValue::Toggle(o.convention.invert_density),
            ),
            (
                Control::InvertColor,
                ControlValue::Toggle(o.convention.invert_color),
            ),
            (Control::ExportFormat, ControlValue::named(o.format)),
            (
                Control::ExportCompression,
                ControlValue::named(o.compression),
            ),
            (
                Control::ExportQuality,
                ControlValue::Number(o.jpeg_quality as f32),
            ),
            (Control::ExportSpace, ControlValue::named(o.space)),
            (Control::ExportSize, ControlValue::Text("full".into())),
            (
                Control::ExportDestination,
                ControlValue::Text("folder".into()),
            ),
            (
                Control::ExportFolder,
                ControlValue::Text(out.to_string_lossy().into_owned()),
            ),
            (
                Control::ExportTemplate,
                ControlValue::Text(o.template.clone()),
            ),
            (Control::ExportIfExists, ControlValue::named(o.if_exists)),
            (Control::ExportMetadata, ControlValue::Toggle(o.metadata)),
        ];
        for (control, value) in set {
            self.s
                .send(Command::SetPreference {
                    control,
                    op: Op::Set { value },
                })
                .with_context(|| format!("{control:?}"))?;
        }
        Ok(())
    }

    /// The scan in the folder: the library's, or imported. A folder that
    /// carries its state keeps it (FR-LIB-12); a fresh one takes `--flat` as
    /// its setup's.
    fn scan(&mut self) -> Result<ScanId> {
        let o = self.opts;
        let (rolls, _) = self.s.snapshot()?;
        let here = same_folder(&o.scan_dir);
        if let Some(scan) = rolls
            .iter()
            .flat_map(|r| &r.scans)
            .find(|s| here(&s.path))
            .map(|s| s.id.clone())
        {
            return Ok(scan);
        }
        let name = o
            .scan_dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "roll".into());
        let target = ImportTarget::NewRoll {
            meta: RollMeta::new(RollId::from(""), name),
        };
        let setup = o.flat.clone().map(|flat| SetupDraft {
            name: "halid convert".into(),
            flat: Some(flat),
            mirrored: o.mirrored.then_some(true),
        });
        let from = self.s.mark();
        let imported = self.s.ask(ShellCommand::ImportScan {
            settings: Some(SettingsChoice::Keep),
            path: o.scan_dir.clone(),
            target,
            setup,
            recipe: None,
            scan_date: None,
        })?;
        self.restored(from);
        match imported {
            Ok(Reply::Imported { scan, .. }) => Ok(scan),
            Ok(other) => bail!("importing {}: {other:?}", o.scan_dir.display()),
            Err(CommandError::AlreadyInLibrary { scan }) => {
                bail!("{}: its scan {scan} is in the library at another folder; locate it in the app first", o.scan_dir.display())
            }
            Err(e) => {
                Err(anyhow!(e)).with_context(|| format!("importing {}", o.scan_dir.display()))
            }
        }
    }

    /// Note the files that came back from their `.bak` since `mark`.
    fn restored(&mut self, mark: usize) {
        for e in self.s.since(mark) {
            if let Event::Restored { files } = e {
                for f in files {
                    self.warn(format!(
                        "{}: damaged; read from its .bak, the save before the last",
                        f.display()
                    ));
                }
            }
        }
    }

    /// Open the variant: `--variant`, else the roll's pick (FR-VER-03).
    fn open(&mut self, scan: &ScanId) -> Result<VariantId> {
        let picked = |s: &Session| -> Result<VariantId> {
            Ok(LibraryFile::new(s.snapshot()?.0)
                .picked_variant(scan)
                .cloned()
                .unwrap_or_else(VariantId::first))
        };
        let mut variant = match &self.opts.variant {
            Some(v) => v.clone(),
            None => picked(self.s)?,
        };
        let from = self.s.mark();
        let mut opened = self.s.ask(Command::OpenScan {
            scan: scan.clone(),
            variant: variant.clone(),
        })?;
        // A pick naming a variant the folder no longer holds is on one it has once the scan is read.
        if self.opts.variant.is_none()
            && matches!(
                opened,
                Err(CommandError::NotFound {
                    what: Thing::Variant,
                    ..
                })
            )
        {
            variant = picked(self.s)?;
            opened = self.s.ask(Command::OpenScan {
                scan: scan.clone(),
                variant: variant.clone(),
            })?;
        }
        self.restored(from);
        match opened {
            Ok(_) => {}
            Err(CommandError::NotFound { .. }) => {
                // The scan's variants, now that it has been read.
                let library = LibraryFile::new(self.s.snapshot()?.0);
                let known: Vec<String> = library
                    .find_scan(scan)
                    .and_then(|(_, entry)| entry.summary.as_ref())
                    .map(|s| s.variants.iter().map(|v| v.id.to_string()).collect())
                    .unwrap_or_default();
                bail!(
                    "--variant: no variant '{variant}' in this scan (it has: {})",
                    if known.is_empty() {
                        "none".into()
                    } else {
                        known.join(", ")
                    }
                );
            }
            Err(e) => return Err(anyhow!(e)).context("opening the scan"),
        }
        Ok(variant)
    }

    /// `--flat`, `--k1` and `--mirrored` as the scan's setup, when it isn't
    /// that already: a setup made from the scan's copy, then copied into it
    /// ("Change setup…", FR-LENS-02).
    fn setup(&mut self, scan: &ScanId) -> Result<()> {
        let o = self.opts;
        let open = self.s.open()?;
        let now = open.scan.setup.clone().unwrap_or_default();
        let had = now.flat_field.as_deref().map(PathBuf::from);
        let flat = o.flat.clone().or(had.clone());
        let k1 = o.k1.unwrap_or(now.k1);
        let mirrored = now.mirrored || o.mirrored;
        let same_flat = match (&flat, &had) {
            (Some(a), Some(b)) => same_folder(a)(b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if same_flat && k1 == now.k1 && mirrored == now.mirrored {
            return Ok(());
        }
        let name = if now.name.is_empty() {
            "halid convert".to_owned()
        } else {
            now.name.clone()
        };
        let Reply::Setup { setup } = self.s.send(Command::CreateSetup { name })? else {
            bail!("the core made no setup")
        };
        let patch = SetupPatch {
            name: None,
            lens: now.lens.clone(),
            magnification: now.magnification,
            k1: Some(k1),
            mirrored: Some(mirrored),
        };
        self.s.send(Command::UpdateSetup {
            setup: setup.id.clone(),
            patch,
        })?;
        self.s
            .send(Command::SetSetupFlat {
                setup: setup.id.clone(),
                flat,
            })
            .context("--flat")?;
        self.s.send(Command::SetScanSetup {
            scan: scan.clone(),
            setup: setup.id,
            apply: true,
        })?;
        Ok(())
    }

    /// The variant's own settings (FR-LIB-13).
    fn variant_settings(&mut self, scan: &ScanId, variant: &VariantId) -> Result<()> {
        let o = self.opts;
        let mut set = Vec::new();
        if let Some(film) = o.film {
            set.push((Control::Process, ControlValue::named(film), "--film"));
        }
        if let Some(source) = o.bw_source {
            set.push((
                Control::BwSource,
                ControlValue::named(source),
                "--bw-source",
            ));
        }
        if let Some(mode) = o.levels {
            set.push((Control::LevelsFrom, ControlValue::named(mode), "--levels"));
        }
        if let Some(clip) = o.clip {
            set.push((
                Control::ClipLow,
                ControlValue::Number(clip.clip_low * 100.0),
                "--clip-low",
            ));
            set.push((
                Control::ClipHigh,
                ControlValue::Number(clip.clip_high * 100.0),
                "--clip-high",
            ));
        }
        for (control, value, flag) in set {
            match self.s.ask(Command::VariantControl {
                scan: scan.clone(),
                variant: variant.clone(),
                control,
                op: Op::Set { value },
            })? {
                Ok(_) => {}
                Err(CommandError::InactiveControl { .. }) => {
                    self.warn(format!("{flag}: only for B&W rolls; ignored"))
                }
                Err(e) => return Err(anyhow!(e)).context(flag),
            }
        }
        Ok(())
    }

    /// Each frame's corners, turns, straightening, perspective and steps.
    fn frame_edits(&mut self) -> Result<()> {
        let o = self.opts;
        let open = self.s.open()?;
        let act = |frame: &halid_core::model::FrameId, action: Action| {
            self.s.ask(Command::ApplyAction {
                frame: frame.clone(),
                action,
            })
        };
        let control = |control: Control, value: ControlValue| Action::Control {
            control,
            op: Op::Set { value },
            run: None,
        };
        if let Some([x0, y0, x1, y1]) = o.crop {
            for f in open.frames.iter().filter(|f| {
                f.edit
                    .geometry
                    .corners
                    .is_none_or(|c| c.origin != CornerOrigin::Placed)
            }) {
                let [w, h] = f
                    .layout
                    .as_ref()
                    .with_context(|| format!("--crop: {} hasn't rendered", f.id))?
                    .capture_size;
                let corners = [
                    [x0 / w, y0 / h],
                    [x1 / w, y0 / h],
                    [x1 / w, y1 / h],
                    [x0 / w, y1 / h],
                ];
                act(&f.id, Action::PlaceCorners { corners })?.context("--crop")?;
            }
        }
        for (key, turns) in &o.rotate {
            let id = frame_id(&open, key, "--rotate")?;
            act(
                &id,
                control(
                    Control::Rotate,
                    ControlValue::Text((turns.rem_euclid(4) * 90).to_string()),
                ),
            )?
            .context("--rotate")?;
        }
        for (key, degrees) in &o.straighten {
            let id = frame_id(&open, key, "--straighten")?;
            act(
                &id,
                control(Control::Straighten, ControlValue::Number(*degrees)),
            )?
            .context("--straighten")?;
        }
        if let Some(p) = o.perspective {
            for f in &open.frames {
                act(&f.id, control(Control::Perspective, ControlValue::named(p)))?
                    .context("--perspective")?;
            }
        }
        // Steps as the user reads them (FR-LAB-05): from each frame's readout
        // to the value asked for, a step at a time.
        let mut inactive = Vec::new();
        for spec in &o.steps {
            let targets: Vec<&FrameView> = if spec.frame == "*" {
                open.frames.iter().collect()
            } else {
                vec![frame_view(&open, &spec.frame, "--steps")?]
            };
            for f in targets {
                let mut now = self.steps_of(&f.id)?;
                for &(c, value) in &spec.values {
                    while now.get(c) != value {
                        let direction = if value > now.get(c) {
                            Direction::Increase
                        } else {
                            Direction::Decrease
                        };
                        match act(
                            &f.id,
                            Action::Step {
                                control: c,
                                direction,
                                coarse: false,
                                run: None,
                            },
                        )? {
                            Ok(_) => {}
                            // The rule is the core's: C, M and Y do nothing on B&W (FR-LAB-13).
                            Err(CommandError::Inactive { .. }) => {
                                inactive.push(f.id.clone());
                                break;
                            }
                            Err(e) => {
                                return Err(anyhow!(e)).with_context(|| format!("--steps {}", f.id))
                            }
                        }
                        let next = self.steps_of(&f.id)?;
                        if next == now {
                            // At its limit.
                            break;
                        }
                        now = next;
                    }
                }
            }
        }
        inactive.dedup();
        for id in inactive {
            self.warn(format!(
                "{id}: C/M/Y steps do nothing on B&W rolls (FR-LAB-13); ignored"
            ));
        }
        Ok(())
    }

    /// A frame's steps as the user reads them, now.
    fn steps_of(&self, frame: &halid_core::model::FrameId) -> Result<halid_core::LabCorrection> {
        Ok(self
            .s
            .open()?
            .frames
            .into_iter()
            .find(|f| &f.id == frame)
            .context("the frame is gone")?
            .steps)
    }

    /// The base eyedropper (FR-CONV-03): on the frame's rebate, the base for
    /// every frame.
    fn base_region(&mut self) -> Result<()> {
        let Some(r) = &self.opts.base_region else {
            return Ok(());
        };
        self.s.wait()?;
        let open = self.s.open()?;
        let f = frame_view(&open, &r.frame, "--base-region")?;
        let [w, h] = f
            .layout
            .as_ref()
            .context("--base-region: the frame hasn't rendered")?
            .capture_size;
        let region = Crop {
            x: r.rect.x as f32 / w,
            y: r.rect.y as f32 / h,
            w: r.rect.w as f32 / w,
            h: r.rect.h as f32 / h,
        };
        match self.s.ask(ShellCommand::SampleBase { frame: f.id.clone(), region, apply: true })? {
            Ok(_) => Ok(()),
            Err(CommandError::NotOnRebate { on }) => bail!("--base-region: the region lies on {}, not the film's rebate, where the base is sampled", surface(on)),
            Err(e) => Err(anyhow!(e)).context("--base-region"),
        }
    }

    /// What's being converted, its flat-field, base and levels, and the
    /// frames detection wasn't sure of.
    fn describe(&mut self, open: &ScanSnapshot) -> Result<()> {
        let log = self.log;
        let (rolls, _) = self.s.snapshot()?;
        let roll = rolls
            .iter()
            .find(|r| r.scans.iter().any(|s| s.id == open.scan.id))
            .map(|r| r.meta.name.clone())
            .unwrap_or_default();
        let v = &open.variant;
        log(&format!(
            "roll '{roll}', variant '{}': {} frames, film {:?}, levels {:?}",
            v.meta.id,
            open.frames.len(),
            v.meta.film_type,
            v.levels.mode
        ));
        let flat = open
            .scan
            .setup
            .as_ref()
            .and_then(|s| s.flat_field.clone())
            .map(PathBuf::from);
        match flat {
            Some(flat) => match self.s.ask(ShellCommand::CheckFlat {
                flat: flat.clone(),
                folder: Some(self.opts.scan_dir.clone()),
            })? {
                Ok(Reply::FlatChecked {
                    warnings,
                    peak,
                    camera,
                }) => {
                    log(&format!(
                        "flat-field: {} ({}, peak {:.0}% of full scale)",
                        flat.display(),
                        camera.unwrap_or_else(|| "camera unknown".into()),
                        100.0 * peak
                    ));
                    for w in warnings {
                        self.warn(w.to_string());
                    }
                }
                // The scan renders without it, as in the app.
                Err(CommandError::Unreadable { problem, .. }) => {
                    self.warn(format!("couldn't read the flat-field {}: {}; converting without it (--flat gives the scan one)", flat.display(), problem_text(problem)));
                }
                Ok(_) => bail!("the flat-field wasn't checked"),
                Err(e) => return Err(anyhow!(e)).context("checking the flat-field"),
            },
            None => {
                let notice = "no flat-field frame: continuing without flat-field correction. Vignetting and uneven light \
                              will read as thinner film at the edges; levels statistics mask the edge falloff (FR-LVL-05). \
                              See \"How to shoot a flat-field frame\" (SPEC §4).";
                log(&format!("notice: {notice}"));
                self.warnings.push(notice.to_owned());
            }
        }
        if let Some(first) = open.frames.first() {
            if let Ok(info) = halid_raw::probe_file(&self.opts.scan_dir.join(&first.file)) {
                for note in &info.notes {
                    self.warn(format!("{} {}: {note}", info.make, info.model));
                }
            }
        }
        for f in &open.frames {
            match f.edit.geometry.corners {
                None => log(&format!(
                    "{} {}: no film found; the whole capture is used",
                    f.id, f.file
                )),
                Some(c) if c.origin == CornerOrigin::Unsure => log(&format!(
                    "{} {}: frame found, but check its crop (detection wasn't sure)",
                    f.id, f.file
                )),
                Some(_) => {}
            }
        }
        let base = v.base.rgb.context(match v.problem {
            Some(_) => "could not sample a film base from any frame",
            None => "the roll wasn't analysed",
        })?;
        log(&format!(
            "film base ({:?}): [{:.4}, {:.4}, {:.4}]",
            v.base.mode, base[0], base[1], base[2]
        ));
        if let Some(lv) = v.levels.roll {
            log(&format!(
                "roll levels: lo [{:.3}, {:.3}, {:.3}] hi [{:.3}, {:.3}, {:.3}]",
                lv.lo[0], lv.lo[1], lv.lo[2], lv.hi[0], lv.hi[1], lv.hi[2]
            ));
        }
        Ok(())
    }

    /// Every frame that isn't skipped, through the app's export runner:
    /// the files written, as each frame ends.
    fn export(&mut self, open: &ScanSnapshot) -> Result<Vec<Output>> {
        let log = self.log;
        let (scan, variant) = (open.scan.id.clone(), open.variant.meta.id.clone());
        let film = open.variant.meta.film_type;
        let frames: Vec<_> = open
            .frames
            .iter()
            .filter(|f| f.edit.state != FrameState::Skipped)
            .map(|f| f.id.clone())
            .collect();
        for f in open
            .frames
            .iter()
            .filter(|f| f.edit.state == FrameState::Skipped)
        {
            log(&format!("{} {}: skipped", f.id, f.file));
        }
        if frames.is_empty() {
            return Ok(Vec::new());
        }
        let scope = ExportScope::Frames {
            frames: frames.clone(),
        };
        let Reply::ExportPlan { plan } = self.s.send(Command::PlanExport {
            scan: scan.clone(),
            variant: variant.clone(),
            scope,
        })?
        else {
            bail!("no export plan")
        };
        if let Some(block) = plan.blocked {
            bail!(blocked(block));
        }
        let mut from = self.s.mark();
        let Reply::ExportStarted { job } = self.s.send(Command::Export {
            scan,
            variant,
            offer: ExportOffer::Frames {
                frames: frames.clone(),
            },
        })?
        else {
            bail!("the export didn't start")
        };
        let mut started = std::collections::HashMap::new();
        let mut outputs = Vec::new();
        let mut failed = Vec::new();
        for _ in 0..frames.len() {
            let (frame, outcome) = self.s.next_event(&mut from, |e| match e {
                Event::Exports { jobs } => {
                    for w in jobs
                        .iter()
                        .filter(|j| j.job == job)
                        .flat_map(|j| &j.writing)
                    {
                        started.entry(w.number).or_insert_with(Instant::now);
                    }
                    None
                }
                Event::FrameExported {
                    job: j,
                    frame,
                    outcome,
                } if *j == job => Some((frame.clone(), outcome.clone())),
                _ => None,
            })?;
            let f = open
                .frames
                .iter()
                .find(|f| f.id == frame)
                .context("an export of a frame the scan hasn't")?;
            let seconds = started
                .get(&f.index)
                .map_or(0.0, |t: &Instant| t.elapsed().as_secs_f64());
            let (path, note) = match outcome {
                FrameOutcome::Written {
                    path,
                    renamed: false,
                } => (path, ""),
                FrameOutcome::Written {
                    path,
                    renamed: true,
                } => (path, " (a file was there: both kept)"),
                FrameOutcome::Replaced { path } => (path, " (replaced the file there)"),
                FrameOutcome::Skipped { path } => (path, " (skipped: a file is there)"),
                FrameOutcome::Failed { reason } => {
                    failed.push(format!("{} {}: {}", f.id, f.file, failure(&reason)));
                    continue;
                }
                FrameOutcome::Cancelled => {
                    failed.push(format!("{} {}: cancelled", f.id, f.file));
                    continue;
                }
            };
            log(&format!(
                "{} {} [{}] → {}{note} ({seconds:.2}s)",
                f.id,
                f.file,
                f.steps.readout(film),
                path.display()
            ));
            outputs.push(Output {
                frame,
                path,
                seconds,
            });
        }
        if !failed.is_empty() {
            bail!(
                "{} frame(s) not exported:\n  {}",
                failed.len(),
                failed.join("\n  ")
            );
        }
        outputs.sort_by_key(|o| open.frames.iter().position(|f| f.id == o.frame));
        Ok(outputs)
    }
}

/// Whether a path is `folder` (or the same file), however it's written.
fn same_folder(folder: &Path) -> impl Fn(&Path) -> bool {
    let canonical = std::fs::canonicalize(folder).ok();
    let folder = folder.to_owned();
    move |p| p == folder || (canonical.is_some() && std::fs::canonicalize(p).ok() == canonical)
}

/// A frame by its key (an ID, a number or a file name), for `flag`.
fn frame_view<'a>(open: &'a ScanSnapshot, key: &str, flag: &str) -> Result<&'a FrameView> {
    let i = open
        .scan
        .find_frame(key)
        .with_context(|| format!("{flag}: no frame '{key}' in this roll"))?;
    let id = &open.scan.frames[i].id;
    open.frames
        .iter()
        .find(|f| &f.id == id)
        .with_context(|| format!("{flag}: no frame '{key}' in this roll"))
}

fn frame_id(open: &ScanSnapshot, key: &str, flag: &str) -> Result<halid_core::model::FrameId> {
    Ok(frame_view(open, key, flag)?.id.clone())
}

/// What a region lies on, in words.
fn surface(on: Surface) -> &'static str {
    match on {
        Surface::Rebate => "the rebate",
        Surface::Image => "the picture",
        Surface::Hole => "a sprocket hole or other light",
        Surface::Holder => "the film holder",
    }
}

/// Why the export can't start, in words.
fn blocked(block: ExportBlock) -> String {
    match block {
        ExportBlock::Offline => "the scan's folder is missing".into(),
        ExportBlock::NotAnalysed => "the roll wasn't analysed: no film base or levels".into(),
        ExportBlock::Template { error } => format!("--template: {error}"),
        ExportBlock::NoFolder => "--out: no folder".into(),
        ExportBlock::NotWritable { folder } => {
            format!("--out: {} can't be written to", folder.display())
        }
    }
}

/// Why a frame wasn't written, in words.
fn failure(reason: &ExportFailure) -> String {
    match reason {
        ExportFailure::RawGone { file } => format!("{file} is gone"),
        ExportFailure::Unreadable { file, problem } => {
            format!("couldn't read {file}: {}", problem_text(*problem))
        }
        ExportFailure::NotWritten { problem } => {
            format!("couldn't be written: {}", problem_text(*problem))
        }
        ExportFailure::Internal => "something went wrong, the log says what".into(),
    }
}

fn problem_text(p: FileProblem) -> &'static str {
    match p {
        FileProblem::NotFound => "it isn't there",
        FileProblem::NoPermission => "not allowed",
        FileProblem::DiskFull => "the disk is full",
        FileProblem::ReadOnly => "its disk or folder can't be written to",
        FileProblem::NotRaw => "it isn't a RAW file Halid reads, or it's damaged",
        FileProblem::Other => "the log says what",
    }
}
