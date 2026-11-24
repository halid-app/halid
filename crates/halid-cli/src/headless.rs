//! A roll converted by the app's engine, run headless, for the golden images
//! (§12) and the tests: imported into a library of its own, its film,
//! flat-field, levels, corners and steps set by the app's commands, then
//! every frame that isn't skipped written by the app's export runner, as
//! 16-bit TIFF with the export settings' defaults.
//!
//! The engine saves the scan's state in its folder, as the app does: a roll
//! converted here is one made for the run, or a copy.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use halid_core::model::{
    FilmType, FrameId, FrameState, IfExists, LevelsMode, RollId, RollMeta, ScanId, VariantId,
};
use halid_core::{LabCorrection, OutputSpace};
use halid_engine::{Dirs, Engine};
use halid_state::controls::{Control, ControlValue, Op};
use halid_state::export::{ExportOffer, ExportScope};
use halid_state::jobs::{JobState, JobView};
use halid_state::{
    Action, Command, CommandError, Direction, Event, FrameView, ImportTarget, Outcome, Reply,
    ScanSnapshot, SettingsChoice, VariantView,
};

use crate::steps::StepSpec;

/// How long the engine may take over its work, or over the export, before
/// the run gives up.
const PATIENCE: Duration = Duration::from_secs(600);

/// A roll to convert, and how.
#[derive(Clone, Debug)]
pub struct Convert {
    /// The scan folder: RAW files, one frame per file.
    pub scan_dir: PathBuf,
    pub out_dir: PathBuf,
    /// The variant's film type; `None` keeps its own.
    pub film: Option<FilmType>,
    /// The flat-field, made the scan's setup's.
    pub flat: Option<PathBuf>,
    /// The variant's levels; `None` keeps its own.
    pub levels: Option<LevelsMode>,
    pub steps: Vec<StepSpec>,
    pub space: OutputSpace,
    /// Every frame's corners at `[x0, y0, x1, y1]`, in full-resolution
    /// source pixels (FR-GEO-01).
    pub crop: Option<[f32; 4]>,
}

impl Convert {
    pub fn new(scan_dir: impl Into<PathBuf>, out_dir: impl Into<PathBuf>) -> Self {
        Self {
            scan_dir: scan_dir.into(),
            out_dir: out_dir.into(),
            film: None,
            flat: None,
            levels: None,
            steps: Vec::new(),
            space: OutputSpace::Srgb,
            crop: None,
        }
    }
}

/// A roll converted.
pub struct Converted {
    pub variant: VariantView,
    /// Every frame, in order, and the file it was written to: none for a
    /// skipped frame.
    pub frames: Vec<(FrameView, Option<PathBuf>)>,
}

/// Convert a roll. The engine's log lines go to the `log` crate's logger.
pub fn convert(c: &Convert) -> Result<Converted> {
    // The app keeps full paths: a scan finds a flat-field in its folder by
    // its path from the folder (§9.6).
    let full = |p: &Path| std::path::absolute(p).with_context(|| p.display().to_string());
    let scan_dir = full(&c.scan_dir)?;
    let out = full(&c.out_dir)?;
    let s = Session::start()?;
    for (control, value) in [
        (Control::ExportSpace, ControlValue::named(c.space)),
        (
            Control::ExportDestination,
            ControlValue::Text("folder".into()),
        ),
        (
            Control::ExportFolder,
            ControlValue::Text(out.to_string_lossy().into_owned()),
        ),
        (
            Control::ExportIfExists,
            ControlValue::named(IfExists::Replace),
        ),
    ] {
        s.send(Command::SetPreference {
            control,
            op: Op::Set { value },
        })
        .with_context(|| format!("{control:?}"))?;
    }
    let scan = s.import(&scan_dir)?;
    let variant = VariantId::first();
    s.send(Command::OpenScan {
        scan: scan.clone(),
        variant: variant.clone(),
    })
    .context("opening the scan")?;
    // The setup and the variant's settings before the analysis is waited
    // for, so the roll is analysed once, with them (§9.3).
    if let Some(flat) = &c.flat {
        s.set_flat(&scan, full(flat)?)?;
    }
    let set = |control, value| {
        s.send(Command::VariantControl {
            scan: scan.clone(),
            variant: variant.clone(),
            control,
            op: Op::Set { value },
        })
        .with_context(|| format!("{control:?}"))
    };
    if let Some(film) = c.film {
        set(Control::Process, ControlValue::named(film))?;
    }
    if let Some(levels) = c.levels {
        set(Control::LevelsFrom, ControlValue::named(levels))?;
    }
    // The frames' edits need their detections.
    s.wait()?;
    let open = s.open()?;
    if let Some([x0, y0, x1, y1]) = c.crop {
        for f in &open.frames {
            let [w, h] = f
                .layout
                .as_ref()
                .with_context(|| format!("{} hasn't rendered", f.id))?
                .capture_size;
            let corners = [
                [x0 / w, y0 / h],
                [x1 / w, y0 / h],
                [x1 / w, y1 / h],
                [x0 / w, y1 / h],
            ];
            s.act(&f.id, Action::PlaceCorners { corners })?
                .context("placing corners")?;
        }
    }
    for spec in &c.steps {
        let frames: Vec<FrameId> = if spec.frame == "*" {
            open.frames.iter().map(|f| f.id.clone()).collect()
        } else {
            let i = open
                .scan
                .find_frame(&spec.frame)
                .with_context(|| format!("steps: no frame '{}' in this roll", spec.frame))?;
            vec![open.scan.frames[i].id.clone()]
        };
        for f in &frames {
            for &(control, value) in &spec.values {
                s.step_to(f, control, value)?;
            }
        }
    }
    s.wait()?;
    let open = s.open()?;
    let files = s.export(&open)?;
    let frames = open
        .frames
        .into_iter()
        .map(|f| {
            let file = files
                .iter()
                .find(|(id, _)| *id == f.id)
                .map(|(_, p)| p.clone());
            (f, file)
        })
        .collect();
    Ok(Converted {
        variant: open.variant,
        frames,
    })
}

/// The engine, headless, and every event it has sent.
struct Session {
    engine: Engine,
    events: Arc<Events>,
    /// Its library, config and preview cache: dropped after it.
    _scratch: tempfile::TempDir,
}

#[derive(Default)]
struct Events {
    seen: Mutex<Vec<Event>>,
    came: Condvar,
}

impl Session {
    fn start() -> Result<Self> {
        let scratch = tempfile::tempdir().context("making a scratch folder")?;
        let events = Arc::new(Events::default());
        let sink = events.clone();
        let engine = Engine::start(Dirs::under(scratch.path()), move |batch| {
            sink.seen.lock().unwrap().extend(batch.events);
            sink.came.notify_all();
        })
        .context("starting the engine")?;
        Ok(Self {
            engine,
            events,
            _scratch: scratch,
        })
    }

    /// A command, and the core's answer to it.
    fn ask(&self, command: Command) -> Result<std::result::Result<Reply, CommandError>> {
        Ok(match self.engine.dispatch(command)?.outcome {
            Outcome::Ok(reply) => Ok(reply),
            Outcome::Error(e) => Err(e),
        })
    }

    /// A command the core must take.
    fn send(&self, command: Command) -> Result<Reply> {
        Ok(self.ask(command)??)
    }

    fn act(
        &self,
        frame: &FrameId,
        action: Action,
    ) -> Result<std::result::Result<Reply, CommandError>> {
        self.ask(Command::ApplyAction {
            frame: frame.clone(),
            action,
        })
    }

    /// How many events have come.
    fn mark(&self) -> usize {
        self.events.seen.lock().unwrap().len()
    }

    /// The open scan, as the core has it now.
    fn open(&self) -> Result<ScanSnapshot> {
        let from = self.mark();
        self.send(Command::Snapshot)?;
        self.events.seen.lock().unwrap()[from..]
            .iter()
            .rev()
            .find_map(|e| match e {
                Event::ScanOpened { snapshot } => Some(*snapshot.clone()),
                _ => None,
            })
            .context("no scan is open")
    }

    /// Wait for the engine's work: the analysis, the renders.
    fn wait(&self) -> Result<()> {
        if !self.engine.wait_idle(PATIENCE)? {
            bail!("the engine was still at work after {PATIENCE:?}");
        }
        Ok(())
    }

    /// The first event from the `from`th on that `pick` takes, giving up
    /// after [`PATIENCE`].
    fn wait_for<T>(&self, mut from: usize, mut pick: impl FnMut(&Event) -> Option<T>) -> Result<T> {
        let until = Instant::now() + PATIENCE;
        let mut seen = self.events.seen.lock().unwrap();
        loop {
            if let Some(t) = seen[from..].iter().find_map(&mut pick) {
                return Ok(t);
            }
            from = seen.len();
            let left = until
                .checked_duration_since(Instant::now())
                .context("the engine stopped moving")?;
            seen = self.events.came.wait_timeout(seen, left).unwrap().0;
        }
    }

    /// The folder imported as a new roll; one that carries its state keeps
    /// it (FR-LIB-12).
    fn import(&self, folder: &Path) -> Result<ScanId> {
        let name = folder
            .file_name()
            .map_or("roll".into(), |n| n.to_string_lossy().into_owned());
        match self.ask(Command::ImportScan {
            settings: Some(SettingsChoice::Keep),
            path: folder.to_owned(),
            target: ImportTarget::NewRoll {
                meta: RollMeta::new(RollId::from(""), name),
            },
            setup: None,
            recipe: None,
            scan_date: None,
        })? {
            Ok(Reply::Imported { scan, .. }) => Ok(scan),
            Ok(other) => bail!("importing {}: {other:?}", folder.display()),
            Err(e) => Err(anyhow!(e)).with_context(|| format!("importing {}", folder.display())),
        }
    }

    /// `flat` as the scan's setup's, as "Change setup…" makes it (FR-LENS-02).
    fn set_flat(&self, scan: &ScanId, flat: PathBuf) -> Result<()> {
        let Reply::Setup { setup } = self.send(Command::CreateSetup {
            name: "golden".into(),
        })?
        else {
            bail!("the core made no setup")
        };
        self.send(Command::SetSetupFlat {
            setup: setup.id.clone(),
            flat: Some(flat),
        })
        .context("the flat-field")?;
        self.send(Command::SetScanSetup {
            scan: scan.clone(),
            setup: setup.id,
            apply: true,
        })?;
        Ok(())
    }

    /// A frame's steps as the user reads them, now.
    fn steps_of(&self, frame: &FrameId) -> Result<LabCorrection> {
        Ok(self
            .open()?
            .frames
            .into_iter()
            .find(|f| &f.id == frame)
            .context("the frame is gone")?
            .steps)
    }

    /// Step a frame's `control` to `value`, a step at a time, as the keys do.
    fn step_to(&self, frame: &FrameId, control: halid_core::LabControl, value: i32) -> Result<()> {
        loop {
            let now = self.steps_of(frame)?.get(control);
            if now == value {
                return Ok(());
            }
            let direction = if value > now {
                Direction::Increase
            } else {
                Direction::Decrease
            };
            let step = Action::Step {
                control,
                direction,
                coarse: false,
                run: None,
            };
            match self.act(frame, step)? {
                Ok(_) => {}
                // C, M and Y do nothing on B&W (FR-LAB-13).
                Err(CommandError::Inactive { .. }) => return Ok(()),
                Err(e) => return Err(anyhow!(e)).with_context(|| format!("steps {frame}")),
            }
            if self.steps_of(frame)?.get(control) == now {
                bail!("steps {frame}: {control:?} stops at {now}");
            }
        }
    }

    /// Every frame that isn't skipped, through the app's export runner: each
    /// frame's file.
    fn export(&self, open: &ScanSnapshot) -> Result<Vec<(FrameId, PathBuf)>> {
        let (scan, variant) = (open.scan.id.clone(), open.variant.meta.id.clone());
        let frames: Vec<FrameId> = open
            .frames
            .iter()
            .filter(|f| f.edit.state != FrameState::Skipped)
            .map(|f| f.id.clone())
            .collect();
        if frames.is_empty() {
            return Ok(Vec::new());
        }
        let Reply::ExportPlan { plan } = self.send(Command::PlanExport {
            scan: scan.clone(),
            variant: variant.clone(),
            scope: ExportScope::Frames {
                frames: frames.clone(),
            },
        })?
        else {
            bail!("no export plan")
        };
        if let Some(block) = plan.blocked {
            bail!("the export can't start: {block:?}");
        }
        let folder = plan.destination.context("no export folder")?;
        let from = self.mark();
        let Reply::ExportStarted { job } = self.send(Command::Export {
            scan,
            variant,
            offer: ExportOffer::Frames {
                frames: frames.clone(),
            },
        })?
        else {
            bail!("the export didn't start")
        };
        let ended: JobView = self.wait_for(from, |e| match e {
            Event::Exports { jobs } => jobs
                .iter()
                .find(|j| j.job == job && matches!(j.state, JobState::Done | JobState::Cancelled))
                .cloned(),
            _ => None,
        })?;
        if ended.state != JobState::Done || !ended.failed.is_empty() {
            bail!("the export failed: {ended:?}");
        }
        Ok(frames
            .into_iter()
            .zip(plan.names.iter().map(|n| folder.join(n)))
            .collect())
    }
}
