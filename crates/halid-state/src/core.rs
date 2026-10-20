//! The core: all of the app's state, and the one function that changes it.
//!
//! [`Core::handle`] takes an [`Input`] and returns an [`Output`]: the
//! response, the batch of events for the UI, and the effects for the shell.
//! It does no I/O. Commands validate before they change anything, so a
//! refused command leaves the state as it was.

mod export;
mod relink;
mod setups;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

use halid_core::geometry::{CornerOrigin, Corners};
use halid_core::model::{
    BaseMode, BaseSettings, FilmType, FrameEdit, FrameId, FrameState, IdSource, LibraryFile, Pick, Preferences, PreferencesFile, RollEntry, RollId, RollMeta, Scan, ScanEntry,
    ScanFile, ScanId, ScanSetup, ScanSummary, SetupsFile, Stock, StocksFile, Variant, VariantId, VariantLook, VariantMeta, CONFIG_SCHEMA_VERSION,
    PREFERENCES_SCHEMA_VERSION,
};
use halid_core::LabControl;
use serde::{Deserialize, Serialize};

use crate::actions::{self, Context};
use crate::contract::*;
use crate::controls::{self, Control, Op, PasteGroup, Scope};
use crate::history::{History, Step};
use crate::preview;
use crate::names;
use crate::query::{self, LibraryQuery, LibraryView};
use crate::template::Token;

/// What the core starts from: the files the shell read at start-up.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct Init {
    pub library: LibraryFile,
    pub custom_stocks: Vec<Stock>,
    pub setups: Vec<ScanSetup>,
    pub preferences: Preferences,
}

/// A loaded scan folder: `scan.json` and its variants, in display order,
/// and what the core has learned of its frames this session. All of it is
/// here, so none of it outlives the scan.
#[derive(Clone, Debug)]
struct ScanDocs {
    file: ScanFile,
    variants: Vec<Variant>,
    /// Frames whose RAW file is gone, as the folder was last read
    /// (FR-DATA-07).
    missing: BTreeSet<FrameId>,
    /// Where its state is kept when its folder can't take it (FR-DATA-02).
    kept_at: Option<PathBuf>,
    /// Each frame's capture size, from its renders: what lays out its
    /// overlays.
    captures: HashMap<FrameId, [u32; 2]>,
    /// Each frame's latest detection (FR-GEO-01): the corners its frames
    /// have unless placed by hand.
    detections: HashMap<FrameId, Option<Corners>>,
    /// Each variant's session, which goes with the variant.
    sessions: HashMap<VariantId, Session>,
}

/// What the core has learned of a variant this session: its undo history
/// (FR-LAB-11), and each frame's revision and last render.
#[derive(Clone, Debug, Default)]
struct Session {
    history: History,
    revs: HashMap<FrameId, u64>,
    stats: HashMap<FrameId, RenderStats>,
}

impl ScanDocs {
    fn new(file: ScanFile, variants: Vec<Variant>) -> Self {
        Self { file, variants, missing: BTreeSet::new(), kept_at: None, captures: HashMap::new(), detections: HashMap::new(), sessions: HashMap::new() }
    }

    /// A variant's session; `None` for a variant the scan doesn't have, so
    /// a late report about a deleted one leaves nothing behind.
    fn session(&mut self, variant: &VariantId) -> Option<&mut Session> {
        self.variants.iter().any(|v| &v.meta.id == variant).then(|| self.sessions.entry(variant.clone()).or_default())
    }

    /// A frame's last render in a variant.
    fn stats(&self, variant: &VariantId, frame: &FrameId) -> Option<&RenderStats> {
        self.sessions.get(variant)?.stats.get(frame)
    }
}

/// A deleted variant, kept so the roll page's undo can bring it back, with
/// its session: its frames can be undone again as they could before.
#[derive(Clone, Debug)]
struct Deleted {
    scan: ScanId,
    position: usize,
    variant: Variant,
    session: Session,
    /// The roll's pick before the delete.
    pick: Option<Pick>,
}

/// An import whose frames are still being read (FR-IMP-04).
#[derive(Clone, Debug, Default)]
struct Importing {
    frames: BTreeSet<FrameId>,
    read: BTreeSet<FrameId>,
    detected: BTreeSet<FrameId>,
    rendered: BTreeSet<FrameId>,
    /// The frames whose files couldn't be read, which count in every stage,
    /// and the files.
    unreadable: BTreeSet<FrameId>,
    failed: Vec<String>,
    /// The frames detection was unsure of.
    check: BTreeSet<FrameId>,
}

impl Importing {
    /// Its progress (FR-IMP-04), and whether it is done: every frame
    /// rendered.
    fn progress(&self, scan: &ScanId) -> (Event, bool) {
        let count = |stage: &BTreeSet<FrameId>| self.frames.iter().filter(|f| stage.contains(*f) || self.unreadable.contains(*f)).count() as u32;
        let (total, rendered) = (self.frames.len() as u32, count(&self.rendered));
        let event = Event::ImportProgress {
            scan: scan.clone(),
            total,
            read: count(&self.read),
            detected: count(&self.detected),
            rendered,
            failed: self.failed.clone(),
            check: self.check.iter().cloned().collect(),
        };
        (event, rendered == total)
    }
}

/// What one input changed, collected until [`Core::finish`].
#[derive(Default)]
struct Tx {
    events: Vec<Event>,
    effects: Vec<Effect>,
    dirty: BTreeSet<DocRef>,
    deleted: Vec<(PathBuf, ScanId, VariantId)>,
    rolls: BTreeSet<RollId>,
    removed: Vec<RollId>,
    view: bool,
    /// Variants to analyse, and frames to render, with the settings they
    /// have when the input is done.
    analyses: BTreeSet<(ScanId, VariantId)>,
    renders: BTreeMap<(ScanId, VariantId), BTreeSet<FrameId>>,
    /// The setups changed.
    setups: bool,
}

impl Tx {
    fn roll(&mut self, roll: &RollId) {
        self.rolls.insert(roll.clone());
        self.dirty.insert(DocRef::Library);
    }

    fn analyse(&mut self, scan: &ScanId, variant: &VariantId) {
        self.analyses.insert((scan.clone(), variant.clone()));
    }

    fn render(&mut self, scan: &ScanId, variant: &VariantId, frames: impl IntoIterator<Item = FrameId>) {
        self.renders.entry((scan.clone(), variant.clone())).or_default().extend(frames);
    }
}

/// How a change to frames goes into their history.
enum Record {
    /// It doesn't: an undo or redo.
    Not,
    /// A change of its own, made from this frame, with its settings before.
    From((FrameId, FrameEdit)),
    /// A drag's later step, made from this frame: amending its first.
    Drag((FrameId, FrameEdit)),
}

pub struct Core {
    rolls: Vec<RollEntry>,
    docs: HashMap<ScanId, ScanDocs>,
    offline: BTreeSet<ScanId>,
    /// Scans whose folders are there but whose saved state can't be read
    /// (NFR-REL-02): they don't open until it can.
    unreadable: BTreeMap<ScanId, StateProblem>,
    custom_stocks: Vec<Stock>,
    setups: Vec<ScanSetup>,
    prefs: Preferences,
    query: LibraryQuery,
    last_view: Option<LibraryView>,
    open: Option<(ScanId, VariantId)>,
    deleted: (Vec<Deleted>, Vec<Deleted>),
    /// The settings copied to paste (FR-ROLL-01), and the groups the last
    /// paste chose.
    /// The frame "Copy" kept, its number, and its settings then, with how
    /// its controls read them (FR-ROLL-01).
    clipboard: Option<(FrameId, u32, FrameEdit, controls::Values)>,
    paste_groups: Vec<PasteGroup>,
    importing: BTreeMap<ScanId, Importing>,
    /// The GPU, as the UI reported it (FR-VIEW-05).
    gpu: GpuStatus,
    /// The flat-field files the shell has checked, and those it is checking.
    flats: BTreeMap<PathBuf, FlatState>,
    checking: BTreeSet<PathBuf>,
    /// The setups as the UI was last told of them.
    last_setups: Vec<SetupView>,
    /// Export destinations the shell checked: whether each can be written
    /// to (FR-EXP-10).
    writable: BTreeMap<PathBuf, bool>,
    /// The export queue (FR-EXP-05).
    exports: crate::jobs::Queue,
    next_rev: u64,
    seq: u64,
    ids: Box<dyn IdSource + Send>,
}

type Result<T> = std::result::Result<T, CommandError>;

/// A frame of the open scan to sample, with what renders it.
#[derive(Clone, Debug, PartialEq)]
pub struct SampleJob {
    pub scan: ScanId,
    pub variant: VariantId,
    pub source: Source,
    pub look: VariantLook,
    pub lab: halid_core::LabConfig,
    pub frame: RenderFrame,
}

fn not_found(what: Thing, id: impl ToString) -> CommandError {
    CommandError::NotFound { what, id: id.to_string() }
}

impl Core {
    pub fn new(init: Init, ids: Box<dyn IdSource + Send>) -> Self {
        Self {
            rolls: init.library.rolls,
            docs: HashMap::new(),
            offline: BTreeSet::new(),
            unreadable: BTreeMap::new(),
            custom_stocks: init.custom_stocks,
            setups: init.setups,
            prefs: init.preferences,
            query: LibraryQuery::default(),
            last_view: None,
            open: None,
            deleted: (Vec::new(), Vec::new()),
            clipboard: None,
            paste_groups: PasteGroup::ALL.to_vec(),
            importing: BTreeMap::new(),
            gpu: GpuStatus::Untested,
            flats: BTreeMap::new(),
            checking: BTreeSet::new(),
            last_setups: Vec::new(),
            writable: BTreeMap::new(),
            exports: crate::jobs::Queue::default(),
            next_rev: 0,
            seq: 0,
            ids,
        }
    }

    /// What a command needs from the shell before the core sees it: the
    /// scans to read, which the shell reports with [`Fact::ScanLoaded`] (or
    /// [`Fact::ScanUnavailable`]), and an export's destination to check,
    /// which it reports with [`Fact::DestinationChecked`].
    pub fn needs(&self, command: &Command) -> Needs {
        // The Export tab's preview: where the open scan's files would go.
        if let (Command::NamePreview { .. }, Some((scan, _))) = (command, &self.open) {
            let writable = if self.offline.contains(scan) { None } else { self.export_destination(scan) };
            return Needs { scans: Vec::new(), writable };
        }
        let scan = match command {
            Command::OpenScan { scan, .. }
            | Command::CreateVariant { scan, .. }
            | Command::RenameVariant { scan, .. }
            | Command::DeleteVariant { scan, .. }
            | Command::SetScanSetup { scan, .. }
            | Command::RelinkFlat { scan, .. }
            | Command::GetVariant { scan, .. }
            | Command::VariantControl { scan, .. }
            | Command::PlanExport { scan, .. }
            | Command::Export { scan, .. } => scan,
            _ => return Needs::default(),
        };
        let scans = match self.scan_entry(scan) {
            Some((_, e)) if !self.docs.contains_key(scan) => vec![ScanToLoad { scan: scan.clone(), folder: e.path.clone() }],
            _ => Vec::new(),
        };
        let writable = match command {
            Command::PlanExport { .. } | Command::Export { .. } if !self.offline.contains(scan) => self.export_destination(scan),
            _ => None,
        };
        Needs { scans, writable }
    }

    /// The number of the last batch: what a reply from the shell itself,
    /// which changes nothing, has caught up with.
    pub fn seq(&self) -> u64 {
        self.seq
    }

    /// What the shell samples a frame of the open scan with (pick neutral,
    /// the base eyedropper, §9.3): its render's inputs.
    pub fn sample_job(&self, frame: &FrameId) -> Result<SampleJob> {
        let (scan, variant, docs) = self.open_docs()?;
        if self.offline.contains(scan) {
            return Err(CommandError::Offline { scan: scan.clone() });
        }
        if !docs.file.scan.frame_ids().any(|id| id == frame) {
            return Err(not_found(Thing::Frame, frame));
        }
        let Some(Effect::Render { source, look, lab, mut frames, .. }) = self.render_effect(scan, variant, &BTreeSet::from([frame.clone()])) else {
            return Err(not_found(Thing::Frame, frame));
        };
        Ok(SampleJob { scan: scan.clone(), variant: variant.clone(), source, look, lab, frame: frames.remove(0) })
    }

    /// Where a scan's folder was last seen.
    pub fn folder_of(&self, scan: &ScanId) -> Option<PathBuf> {
        self.folder(scan)
    }

    /// Every scan in the library, with its folder: the shell checks them at
    /// start-up (FR-LIB-11).
    pub fn scans(&self) -> Vec<(ScanId, PathBuf)> {
        self.rolls.iter().flat_map(|r| r.scans.iter().map(|s| (s.id.clone(), s.path.clone()))).collect()
    }

    pub fn handle(&mut self, input: Input) -> Output {
        self.seq += 1;
        let mut tx = Tx::default();
        let outcome = match input {
            Input::Command(c) => self.command(c, &mut tx),
            Input::Fact(f) => self.fact(f, &mut tx),
        };
        let outcome = match outcome {
            Ok(reply) => Outcome::Ok(reply),
            Err(e) => Outcome::Error(e),
        };
        self.finish(&mut tx);
        Output { response: Response { seq: self.seq, outcome }, batch: Batch { seq: self.seq, events: tx.events }, effects: tx.effects }
    }

    // ---- lookups ------------------------------------------------------------

    fn roll_index(&self, roll: &RollId) -> Result<usize> {
        self.rolls.iter().position(|r| &r.meta.id == roll).ok_or_else(|| not_found(Thing::Roll, roll))
    }

    fn scan_entry(&self, scan: &ScanId) -> Option<(&RollEntry, &ScanEntry)> {
        self.rolls.iter().find_map(|r| r.scans.iter().find(|s| &s.id == scan).map(|s| (r, s)))
    }

    fn roll_of(&self, scan: &ScanId) -> Result<RollId> {
        self.scan_entry(scan).map(|(r, _)| r.meta.id.clone()).ok_or_else(|| not_found(Thing::Scan, scan))
    }

    fn docs(&self, scan: &ScanId) -> Result<&ScanDocs> {
        self.scan_entry(scan).ok_or_else(|| not_found(Thing::Scan, scan))?;
        self.docs.get(scan).ok_or_else(|| self.not_loaded(scan))
    }

    /// Why a library scan's files aren't loaded: its saved state can't be
    /// read, or the shell hasn't read them yet.
    fn not_loaded(&self, scan: &ScanId) -> CommandError {
        match self.unreadable.get(scan) {
            Some(problem) => CommandError::UnreadableState { problem: problem.clone() },
            None => CommandError::NotLoaded { scan: scan.clone() },
        }
    }

    fn folder(&self, scan: &ScanId) -> Option<PathBuf> {
        self.scan_entry(scan).map(|(_, e)| e.path.clone())
    }

    fn open_docs(&self) -> Result<(&ScanId, &VariantId, &ScanDocs)> {
        let (scan, variant) = self.open.as_ref().ok_or(CommandError::NoOpenScan)?;
        Ok((scan, variant, self.docs.get(scan).ok_or(CommandError::NoOpenScan)?))
    }

    // ---- commands -----------------------------------------------------------

    fn command(&mut self, command: Command, tx: &mut Tx) -> Result<Reply> {
        match command {
            Command::Snapshot => {
                self.snapshot(tx);
                Ok(Reply::Done)
            }
            Command::GetVariant { scan, variant } => self.variant_view(&scan, &variant).map(|variant| Reply::Variant { variant }),
            Command::VariantControl { scan, variant, control, op } => self.variant_control(&scan, &variant, control, &op, tx),
            Command::CreateSetup { name } => self.create_setup(&name, tx),
            Command::UpdateSetup { setup, patch } => self.update_setup(&setup, patch, tx),
            Command::SetSetupFlat { setup, flat } => self.set_setup_flat(&setup, flat, tx),
            Command::DeleteSetup { setup } => self.delete_setup(&setup, tx),
            Command::SetScanSetup { scan, setup } => self.set_scan_setup(&scan, &setup, tx),
            Command::RelinkFlat { scan, flat } => self.relink_flat(&scan, flat, tx),
            Command::GpuFixtures => {
                let [c41, bw] = preview::fixtures();
                Ok(Reply::GpuFixtures { c41, bw })
            }
            Command::ReportGpu { report } => {
                let was = self.preview_mode();
                self.gpu = preview::status(report);
                let mode = self.preview_mode();
                if mode != was {
                    tx.events.push(Event::PreviewMode { mode });
                }
                Ok(Reply::Done)
            }
            Command::GetCatalog => Ok(Reply::Catalog {
                formats: halid_core::model::Format::NAMED.into_iter().map(FormatInfo::of).collect(),
                stocks: halid_core::model::stock::catalog().to_vec(),
                raw_extensions: halid_core::model::RAW_EXTENSIONS.iter().map(|e| e.to_string()).collect(),
                controls: Control::ALL.map(Control::spec).to_vec(),
                tokens: Token::ALL.map(Token::spec).to_vec(),
            }),
            Command::PlanExport { scan, variant, scope } => self.plan_export(&scan, &variant, &scope).map(|plan| Reply::ExportPlan { plan: Box::new(plan) }),
            Command::Export { scan, variant, offer } => self.export(&scan, &variant, offer, tx),
            Command::CancelJob { job } => {
                let next = self.exports.cancel(job).ok_or_else(|| not_found(Thing::Job, job))?;
                self.queue_changed(next, tx);
                Ok(Reply::Done)
            }
            Command::CancelAll => {
                let next = self.exports.cancel_all();
                self.queue_changed(next, tx);
                Ok(Reply::Done)
            }
            Command::ClearJobs => {
                self.exports.clear();
                self.queue_changed(Default::default(), tx);
                Ok(Reply::Done)
            }
            Command::NamePreview { frame } => {
                let (scan, variant, _) = self.open_docs()?;
                let preview = self.name_preview(scan, variant, &frame).ok_or_else(|| not_found(Thing::Frame, &frame))?;
                Ok(Reply::NamePreview { preview })
            }
            Command::SetLibraryQuery { query } => {
                self.query = query;
                tx.view = true;
                Ok(Reply::Done)
            }
            Command::SuggestRollName { stock, shot } => {
                let (name, seq) = names::suggest(stock.as_ref(), &shot, &self.rolls);
                Ok(Reply::RollName { name, seq })
            }
            Command::UpdateRollMeta { roll, patch } => self.update_roll_meta(&roll, patch, tx),
            Command::AddCustomStock { name, process, iso } => {
                if name.trim().is_empty() {
                    return Err(CommandError::EmptyName);
                }
                let stock = Stock::custom(&name, process, iso);
                self.save_custom_stock(&stock, tx);
                Ok(Reply::Stock { stock })
            }
            Command::SetPreferences { preferences } => {
                self.set_preferences(preferences, tx);
                Ok(Reply::Done)
            }
            Command::SetPreference { control, op } => {
                let preferences = controls::apply_preferences(control, &op, &self.prefs)?;
                self.set_preferences(preferences, tx);
                Ok(Reply::Done)
            }
            Command::CreateVariant { scan, from, name } => self.create_variant(&scan, from, name, tx),
            Command::RenameVariant { scan, variant, name } => self.rename_variant(&scan, &variant, &name, tx),
            Command::DeleteVariant { scan, variant } => self.delete_variant(&scan, &variant, tx),
            Command::SetPick { roll, pick } => {
                let i = self.roll_index(&roll)?;
                let exists = self.rolls[i].scans.iter().any(|s| s.id == pick.scan)
                    && match self.docs.get(&pick.scan) {
                        Some(d) => d.variants.iter().any(|v| v.meta.id == pick.variant),
                        None => self.scan_entry(&pick.scan).and_then(|(_, e)| e.summary.as_ref()).is_some_and(|s| s.variants.iter().any(|v| v.id == pick.variant)),
                    };
                if !exists {
                    return Err(not_found(Thing::Variant, &pick.variant));
                }
                self.rolls[i].pick = Some(pick);
                tx.roll(&roll);
                Ok(Reply::Done)
            }
            Command::RemoveFromLibrary { target } => self.remove(target, tx),
            Command::LibraryUndo => self.library_undo(tx),
            Command::LibraryRedo => self.library_redo(tx),
            Command::OpenScan { scan, variant } => {
                let docs = self.docs.get(&scan).ok_or_else(|| {
                    if self.offline.contains(&scan) {
                        CommandError::Offline { scan: scan.clone() }
                    } else if self.scan_entry(&scan).is_some() {
                        self.not_loaded(&scan)
                    } else {
                        not_found(Thing::Scan, &scan)
                    }
                })?;
                if !docs.variants.iter().any(|v| v.meta.id == variant) {
                    return Err(not_found(Thing::Variant, &variant));
                }
                self.open = Some((scan.clone(), variant.clone()));
                let snapshot = self.scan_snapshot().expect("just opened");
                tx.render(&scan, &variant, snapshot.frames.iter().map(|f| f.id.clone()));
                // Detection again, from the engine's cache: where each frame
                // was found, which corners placed by hand can go back to.
                tx.analyse(&scan, &variant);
                tx.events.push(Event::ScanOpened { snapshot: Box::new(snapshot) });
                Ok(Reply::Done)
            }
            Command::CloseScan => {
                if self.open.take().is_some() {
                    tx.events.push(Event::ScanClosed);
                }
                Ok(Reply::Done)
            }
            Command::ApplyAction { frame, action } => self.apply_action(&frame, action, tx),
            Command::DetectAgain { frames } => self.detect_again(&frames, tx),
            Command::FitCrop { frame, crop, hold, drawn_in } => {
                let (scan, variant, docs) = self.open_docs()?;
                let v = docs.variants.iter().find(|v| &v.meta.id == variant).expect("open variant exists");
                let edit = v.frame(&frame).ok_or_else(|| not_found(Thing::Frame, &frame))?;
                let resolved = self.resolve(scan, &frame, &edit.geometry).ok_or(CommandError::NoCapture)?;
                let turn = resolved.view_turn();
                Ok(Reply::Crop { crop: resolved.fit_view_crop(crop, hold, drawn_in.unwrap_or(turn)), turn })
            }
            Command::CopySettings { frame } => {
                let (scan, variant, docs) = self.open_docs()?;
                let v = docs.variants.iter().find(|v| &v.meta.id == variant).expect("open variant exists");
                let edit = v.frame(&frame).ok_or_else(|| not_found(Thing::Frame, &frame))?.clone();
                let index = docs.file.scan.frames.iter().find(|f| f.id == frame).map_or(0, |f| f.index);
                let (scan, variant) = (scan.clone(), variant.clone());
                let read = self.frame_rules(&scan, &variant, &frame).map(|rules| controls::frame_values(&edit, &rules)).unwrap_or_default();
                self.clipboard = Some((frame, index, edit, read));
                tx.events.extend(self.clipboard_event());
                Ok(Reply::Done)
            }
            Command::Paste { frames, groups } => self.paste(&frames, groups, tx),
            Command::Undo { frame } => self.undo(&frame, true, tx),
            Command::Redo { frame } => self.undo(&frame, false, tx),
            Command::SetActiveFrame { frame } => {
                let (scan, variant, docs) = self.open_docs()?;
                let index = docs.file.scan.frames.iter().find(|f| f.id == frame).ok_or_else(|| not_found(Thing::Frame, &frame))?.index;
                let (scan, variant) = (scan.clone(), variant.clone());
                let v = self.variant_mut(&scan, &variant).expect("open");
                if v.strip.active_frame != index {
                    v.strip.active_frame = index;
                    tx.dirty.insert(DocRef::Variant { scan, variant });
                }
                Ok(Reply::Done)
            }
        }
    }

    fn snapshot(&mut self, tx: &mut Tx) {
        self.last_setups = self.setup_views();
        tx.events.push(Event::Library {
            rolls: self.rolls.clone(),
            offline: self.offline.iter().cloned().collect(),
            custom_stocks: self.custom_stocks.clone(),
            setups: self.last_setups.clone(),
            flats: self.flat_checks(),
        });
        tx.events.push(Event::Preferences { preferences: self.prefs.clone(), controls: controls::preference_values(&self.prefs) });
        tx.events.push(Event::PreviewMode { mode: self.preview_mode() });
        self.last_view = None;
        tx.view = true;
        if let Some(snapshot) = self.scan_snapshot() {
            tx.events.push(Event::ScanOpened { snapshot: Box::new(snapshot) });
        }
        tx.events.extend(self.clipboard_event());
        tx.events.push(Event::Exports { jobs: self.exports.views() });
    }

    /// What "Copy" kept, as the UI shows it.
    fn clipboard_event(&self) -> Option<Event> {
        let (frame, index, edit, read) = self.clipboard.as_ref()?;
        Some(Event::Clipboard {
            copied: Box::new(Copied {
                frame: frame.clone(),
                index: *index,
                edit: edit.clone(),
                controls: read.clone(),
                steps: self.prefs.steps.read(edit.lab),
                groups: self.paste_groups.clone(),
            }),
        })
    }

    fn update_roll_meta(&mut self, roll: &RollId, patch: RollPatch, tx: &mut Tx) -> Result<Reply> {
        let i = self.roll_index(roll)?;
        let mut meta = self.rolls[i].meta.clone();
        if let Some(name) = patch.name {
            let name = name.trim();
            if name.is_empty() {
                return Err(CommandError::EmptyName);
            }
            meta.name = name.to_owned();
        }
        if let Some(stock) = patch.stock {
            meta.stock = stock;
        }
        if let Some(format) = patch.format {
            meta.format = format;
        }
        if let Some(shot) = patch.shot {
            meta.shot = halid_core::model::ShotDates::new(shot.start, shot.end);
        }
        if let Some(seq) = patch.seq {
            meta.seq = seq;
        }
        for (field, value) in [(&mut meta.camera, patch.camera), (&mut meta.lens, patch.lens), (&mut meta.notes, patch.notes)] {
            if let Some(v) = value {
                *field = v;
            }
        }
        if meta == self.rolls[i].meta {
            return Ok(Reply::Done);
        }
        if let Some(stock) = &meta.stock {
            self.remember_stock(stock, tx);
        }
        self.rolls[i].meta = meta;
        tx.roll(roll);
        let scans: Vec<ScanId> = self.rolls[i].scans.iter().map(|s| s.id.clone()).collect();
        for scan in scans {
            self.sync_roll_copy(&scan, tx);
        }
        Ok(Reply::Done)
    }

    /// New preferences (FR-DATA-06). New step sizes change every render
    /// (FR-LAB-04): the loaded scans' frames are rendered again, and their
    /// thumbnails named by their new looks. A new convention or key preset
    /// changes no render.
    fn set_preferences(&mut self, preferences: Preferences, tx: &mut Tx) {
        // As the registry allows them.
        let preferences = controls::clamp_preferences(preferences);
        if preferences == self.prefs {
            return;
        }
        let renders = preferences.lab != self.prefs.lab;
        let reads = preferences.steps != self.prefs.steps;
        let previews = preferences.preview != self.prefs.preview;
        tx.dirty.insert(DocRef::Preferences);
        tx.events.push(Event::Preferences { preferences: preferences.clone(), controls: controls::preference_values(&preferences) });
        self.prefs = preferences;
        if previews {
            tx.events.push(Event::PreviewMode { mode: self.preview_mode() });
        }
        // The open frames' readouts, in the new convention.
        if reads && !renders {
            if let Some(snapshot) = self.scan_snapshot() {
                tx.events.push(Event::FramesChanged { frames: snapshot.frames });
            }
        }
        if renders {
            let loaded: Vec<(ScanId, Vec<VariantId>)> = self.docs.iter().map(|(s, d)| (s.clone(), d.variants.iter().map(|v| v.meta.id.clone()).collect())).collect();
            for (scan, variants) in loaded {
                for variant in variants {
                    self.render_all(&scan, &variant, tx);
                }
                self.refresh_summary(&scan, tx);
            }
        }
    }

    /// Custom stocks are saved for reuse (FR-LIB-03): one a roll uses that
    /// isn't saved yet (a folder from another library brings its own).
    fn remember_stock(&mut self, stock: &Stock, tx: &mut Tx) {
        if stock.is_custom() && !self.custom_stocks.iter().any(|s| s.id == stock.id) {
            self.save_custom_stock(stock, tx);
        }
    }

    /// A custom stock as entered: new, or a saved one of that name with a
    /// new process or ISO. Rolls already on it keep their own copy.
    fn save_custom_stock(&mut self, stock: &Stock, tx: &mut Tx) {
        match self.custom_stocks.iter().position(|s| s.id == stock.id) {
            Some(i) if &self.custom_stocks[i] == stock => return,
            Some(i) => self.custom_stocks[i] = stock.clone(),
            None => self.custom_stocks.push(stock.clone()),
        }
        tx.dirty.insert(DocRef::CustomStocks);
        tx.events.push(Event::CustomStocks { stocks: self.custom_stocks.clone() });
    }

    /// The setup an import asks for (FR-IMP-06): the setup of that name, its
    /// flat-field replaced by a new one the import brings (the newest of the
    /// rig it stands for), or a new setup. Either way it becomes the last
    /// used, first in the list. The scan's copy has the import's flat, or
    /// none. A draft with no name and no flat is no setup.
    fn use_setup(&mut self, draft: SetupDraft, tx: &mut Tx) -> Option<ScanSetup> {
        let flat = draft.flat.map(|p| p.display().to_string());
        let name = match draft.name.split_whitespace().collect::<Vec<_>>().join(" ") {
            n if !n.is_empty() => n,
            _ if flat.is_some() => "Scan setup".to_owned(),
            _ => return None,
        };
        let found = self.setups.iter().position(|s| s.name == name);
        let mut setup = match found {
            Some(i) => self.setups.remove(i),
            None => ScanSetup::new(&name, flat.clone(), &self.setups),
        };
        let was = setup.clone();
        if flat.is_some() {
            setup.flat_field = flat.clone();
        }
        self.setups.insert(0, setup.clone());
        if found != Some(0) || setup != was {
            tx.dirty.insert(DocRef::Setups);
            tx.setups = true;
        }
        Some(ScanSetup { flat_field: flat, ..setup })
    }

    /// Count an imported scan's frames as they are read (FR-IMP-04).
    fn track_import(&mut self, scan: &ScanId, tx: &mut Tx) {
        let frames: BTreeSet<FrameId> = self.docs.get(scan).map(|d| d.file.scan.frame_ids().cloned().collect()).unwrap_or_default();
        self.importing.insert(scan.clone(), Importing { frames, ..Default::default() });
        self.import_progress(scan, tx);
    }

    /// An import's progress, after a stage moved on; a finished import is
    /// no longer tracked.
    fn import_progress(&mut self, scan: &ScanId, tx: &mut Tx) {
        let Some(imp) = self.importing.get(scan) else { return };
        let (event, done) = imp.progress(scan);
        tx.events.push(event);
        if done {
            self.importing.remove(scan);
        }
    }

    /// Bring a loaded scan's copy of its roll's metadata up to the library's,
    /// which wins (§9.6). A new stock moves variants that still had the old
    /// stock's film type to the new one's (FR-IMP-05). A new format gives
    /// every frame a crop at its aspect (FR-GEO-02): every variant is
    /// analysed and rendered again.
    fn sync_roll_copy(&mut self, scan: &ScanId, tx: &mut Tx) {
        let Some((roll, _)) = self.scan_entry(scan) else { return };
        let meta = roll.meta.clone();
        let Some(docs) = self.docs.get_mut(scan) else { return };
        if docs.file.roll == meta {
            return;
        }
        let film = |m: &RollMeta| m.stock.as_ref().map(|s| s.process.film_type()).unwrap_or_default();
        let (old, new) = (film(&docs.file.roll), film(&meta));
        let reformatted = docs.file.roll.format.aspect() != meta.format.aspect();
        docs.file.roll = meta;
        tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
        if reformatted {
            let variants: Vec<VariantId> = docs.variants.iter().map(|v| v.meta.id.clone()).collect();
            for variant in variants {
                tx.analyse(scan, &variant);
                self.render_all(scan, &variant, tx);
            }
            self.refresh_summary(scan, tx);
        }
        let Some(docs) = self.docs.get_mut(scan) else { return };
        if old == new {
            return;
        }
        let mut moved = Vec::new();
        for v in docs.variants.iter_mut().filter(|v| v.meta.film_type == old) {
            v.meta.film_type = new;
            moved.push(v.meta.id.clone());
        }
        for variant in moved {
            tx.dirty.insert(DocRef::Variant { scan: scan.clone(), variant: variant.clone() });
            tx.analyse(scan, &variant);
            if self.open.as_ref() == Some(&(scan.clone(), variant.clone())) {
                self.variant_changed(tx);
            }
            self.render_all(scan, &variant, tx);
        }
        self.refresh_summary(scan, tx);
    }

    fn create_variant(&mut self, scan: &ScanId, from: VariantSource, name: Option<String>, tx: &mut Tx) -> Result<Reply> {
        let docs = self.docs(scan)?;
        let template = match &from {
            VariantSource::Duplicate { variant } => docs.variants.iter().find(|v| &v.meta.id == variant).ok_or_else(|| not_found(Thing::Variant, variant))?,
            VariantSource::Auto => docs.variants.first().expect("a loaded scan has a variant"),
        };
        // Unnamed: "variant 3" from auto, "warm copy" (then "warm copy 2") for a duplicate.
        let taken_name = |n: &str| docs.variants.iter().any(|v| v.meta.name == n);
        let name = match name.map(|n| n.trim().to_owned()) {
            Some(n) if n.is_empty() => return Err(CommandError::EmptyName),
            Some(n) => n,
            None => match &from {
                VariantSource::Auto => format!("variant {}", docs.variants.len() + 1),
                VariantSource::Duplicate { .. } => {
                    let base = format!("{} copy", template.meta.name);
                    (1..).map(|k| if k == 1 { base.clone() } else { format!("{base} {k}") }).find(|n| !taken_name(n)).expect("unbounded")
                }
            },
        };
        let template = template.clone();
        let taken: BTreeSet<VariantId> = docs.variants.iter().map(|v| v.meta.id.clone()).collect();
        let stock_film = docs.file.roll.stock.as_ref().map(|s| s.process.film_type());
        let scan_frames = docs.file.scan.clone();
        let id = loop {
            let id = VariantId::generate(self.ids.as_mut());
            if !taken.contains(&id) {
                break id;
            }
        };
        let meta = VariantMeta { id: id.clone(), name, ..template.meta.clone() };
        let variant = match from {
            VariantSource::Duplicate { .. } => Variant { meta, ..template },
            VariantSource::Auto => {
                // From auto: every frame at auto, on the scan's film base and
                // levels until the analysis has run for it.
                let mut v = Variant::new(VariantMeta { bw_source: Default::default(), ..meta }, &scan_frames);
                v.meta.film_type = stock_film.unwrap_or(template.meta.film_type);
                v.base = template.base;
                v.levels = template.levels;
                tx.analyse(scan, &id);
                v
            }
        };
        self.docs.get_mut(scan).expect("loaded").variants.push(variant);
        tx.dirty.insert(DocRef::Variant { scan: scan.clone(), variant: id.clone() });
        self.refresh_summary(scan, tx);
        Ok(Reply::VariantCreated { variant: id })
    }

    fn rename_variant(&mut self, scan: &ScanId, variant: &VariantId, name: &str, tx: &mut Tx) -> Result<Reply> {
        self.docs(scan)?;
        let name = name.trim();
        if name.is_empty() {
            return Err(CommandError::EmptyName);
        }
        let v = self.variant_mut(scan, variant).ok_or_else(|| not_found(Thing::Variant, variant))?;
        if v.meta.name == name {
            return Ok(Reply::Done);
        }
        v.meta.name = name.to_owned();
        tx.dirty.insert(DocRef::Variant { scan: scan.clone(), variant: variant.clone() });
        if self.open.as_ref() == Some(&(scan.clone(), variant.clone())) {
            self.variant_changed(tx);
        }
        self.refresh_summary(scan, tx);
        Ok(Reply::Done)
    }

    fn delete_variant(&mut self, scan: &ScanId, variant: &VariantId, tx: &mut Tx) -> Result<Reply> {
        let docs = self.docs(scan)?;
        let position = docs.variants.iter().position(|v| &v.meta.id == variant).ok_or_else(|| not_found(Thing::Variant, variant))?;
        if docs.variants.len() == 1 {
            return Err(CommandError::LastVariant);
        }
        let roll = self.roll_of(scan)?;
        let deleted = self.remove_variant(&roll, scan, position, tx);
        self.deleted.0.push(deleted);
        self.deleted.1.clear();
        Ok(Reply::Done)
    }

    /// Remove a variant; if it was the pick, the pick moves to its neighbour
    /// (the one before it, else the one after).
    fn remove_variant(&mut self, roll: &RollId, scan: &ScanId, position: usize, tx: &mut Tx) -> Deleted {
        let docs = self.docs.get_mut(scan).expect("loaded");
        let variant = docs.variants.remove(position);
        let session = docs.sessions.remove(&variant.meta.id).unwrap_or_default();
        let neighbour = docs.variants[position.saturating_sub(1).min(docs.variants.len() - 1)].meta.id.clone();
        let i = self.roll_index(roll).expect("exists");
        let pick = self.rolls[i].pick.clone();
        if pick.as_ref() == Some(&Pick { scan: scan.clone(), variant: variant.meta.id.clone() }) {
            self.rolls[i].pick = Some(Pick { scan: scan.clone(), variant: neighbour });
        }
        if self.open.as_ref() == Some(&(scan.clone(), variant.meta.id.clone())) {
            self.open = None;
            tx.events.push(Event::ScanClosed);
        }
        if let Some(folder) = self.folder(scan) {
            tx.deleted.push((folder, scan.clone(), variant.meta.id.clone()));
        }
        tx.dirty.remove(&DocRef::Variant { scan: scan.clone(), variant: variant.meta.id.clone() });
        tx.roll(roll);
        self.refresh_summary(scan, tx);
        Deleted { scan: scan.clone(), position, variant, session, pick }
    }

    fn library_undo(&mut self, tx: &mut Tx) -> Result<Reply> {
        let Some(mut d) = self.deleted.0.pop() else { return Ok(Reply::Nothing) };
        let (Ok(roll), true) = (self.roll_of(&d.scan), self.docs.contains_key(&d.scan)) else {
            // The scan has left the library or isn't loaded: nothing to restore into.
            return Ok(Reply::Nothing);
        };
        let docs = self.docs.get_mut(&d.scan).expect("loaded");
        let id = d.variant.meta.id.clone();
        docs.variants.insert(d.position.min(docs.variants.len()), d.variant.clone());
        docs.sessions.insert(id.clone(), std::mem::take(&mut d.session));
        let i = self.roll_index(&roll).expect("exists");
        self.rolls[i].pick = d.pick.clone();
        tx.dirty.insert(DocRef::Variant { scan: d.scan.clone(), variant: id.clone() });
        tx.roll(&roll);
        self.refresh_summary(&d.scan, tx);
        let reply = Reply::VariantRestored { scan: d.scan.clone(), variant: id };
        self.deleted.1.push(d);
        Ok(reply)
    }

    fn library_redo(&mut self, tx: &mut Tx) -> Result<Reply> {
        let Some(d) = self.deleted.1.pop() else { return Ok(Reply::Nothing) };
        let Ok(roll) = self.roll_of(&d.scan) else { return Ok(Reply::Nothing) };
        let Some(position) = self.docs.get(&d.scan).and_then(|docs| docs.variants.iter().position(|v| v.meta.id == d.variant.meta.id)) else {
            return Ok(Reply::Nothing);
        };
        let deleted = self.remove_variant(&roll, &d.scan, position, tx);
        let reply = Reply::VariantDeleted { scan: deleted.scan.clone(), variant: deleted.variant.meta.id.clone() };
        self.deleted.0.push(deleted);
        Ok(reply)
    }

    fn remove(&mut self, target: RemoveTarget, tx: &mut Tx) -> Result<Reply> {
        let (roll, scans): (RollId, Vec<ScanId>) = match &target {
            RemoveTarget::Roll { roll } => {
                let i = self.roll_index(roll)?;
                (roll.clone(), self.rolls[i].scans.iter().map(|s| s.id.clone()).collect())
            }
            RemoveTarget::Scan { scan } => (self.roll_of(scan)?, vec![scan.clone()]),
        };
        let i = self.roll_index(&roll)?;
        self.rolls[i].scans.retain(|s| !scans.contains(&s.id));
        if self.rolls[i].scans.is_empty() {
            self.rolls.remove(i);
            tx.removed.push(roll.clone());
            tx.dirty.insert(DocRef::Library);
        } else {
            let entry = &mut self.rolls[i];
            if entry.pick.as_ref().is_some_and(|p| scans.contains(&p.scan)) {
                entry.pick = entry.scans.iter().find_map(|s| {
                    let first = s.summary.as_ref()?.variants.first()?;
                    Some(Pick { scan: s.id.clone(), variant: first.id.clone() })
                });
            }
            tx.roll(&roll);
        }
        for scan in &scans {
            self.docs.remove(scan);
            self.offline.remove(scan);
            self.unreadable.remove(scan);
            self.importing.remove(scan);
            self.deleted.0.retain(|d| &d.scan != scan);
            self.deleted.1.retain(|d| &d.scan != scan);
            if self.open.as_ref().is_some_and(|(s, _)| s == scan) {
                self.open = None;
                tx.events.push(Event::ScanClosed);
            }
        }
        Ok(Reply::Done)
    }

    // ---- frames ---------------------------------------------------------------

    fn apply_action(&mut self, frame: &FrameId, action: Action, tx: &mut Tx) -> Result<Reply> {
        let (scan, variant, docs) = self.open_docs()?;
        if self.offline.contains(scan) {
            return Err(CommandError::Offline { scan: scan.clone() });
        }
        let (scan, variant) = (scan.clone(), variant.clone());
        // A variant's setting changes the variant; a preference isn't an action.
        // A drag's later steps, and a run's, amend the change they began with.
        let drag = matches!(action, Action::Control { drag: true, .. } | Action::Step { run: true, .. });
        if let Action::Control { control, op, .. } = &action {
            match control.spec().scope {
                Scope::Variant => {
                    docs.file.scan.frame_ids().find(|id| *id == frame).ok_or_else(|| not_found(Thing::Frame, frame))?;
                    let v = docs.variants.iter().find(|v| v.meta.id == variant).expect("open variant exists");
                    let look = controls::apply_variant(*control, op, &v.look())?;
                    return Ok(self.change_variant(&scan, &variant, look, drag, tx));
                }
                Scope::Preferences => return Err(CommandError::WrongScope { control: *control, scope: Scope::Preferences }),
                Scope::Frame => {}
            }
        }
        let v = docs.variants.iter().find(|v| v.meta.id == variant).expect("open variant exists");
        let order: Vec<&FrameId> = docs.file.scan.frame_ids().collect();
        let at = order.iter().position(|id| *id == frame).ok_or_else(|| not_found(Thing::Frame, frame))?;
        let frames: Vec<&FrameEdit> = order.iter().map(|id| v.frame(id).expect("conformed")).collect();
        let ctx = Context {
            film: v.meta.film_type,
            steps: self.prefs.steps,
            frames_per_strip: docs.file.roll.format.frames_per_strip(),
            rendered_levels: docs.stats(&variant, frame).and_then(|s| s.levels),
            capture: docs.captures.get(frame).copied(),
            optics: docs.file.scan.optics(docs.file.roll.format),
        };
        let changes: Vec<(FrameId, FrameEdit)> = actions::apply(&frames, at, action, &ctx)?.into_iter().map(|(j, edit)| (order[j].clone(), edit)).collect();
        let source = (frame.clone(), frames[at].clone());
        let n = self.change_frames(&scan, &variant, changes, if drag { Record::Drag(source) } else { Record::From(source) }, tx);
        Ok(Reply::Changed { frames: n })
    }

    /// A variant of a loaded scan, as the UI shows it.
    fn variant_view(&self, scan: &ScanId, variant: &VariantId) -> Result<VariantView> {
        let docs = self.docs(scan)?;
        let v = docs.variants.iter().find(|v| &v.meta.id == variant).ok_or_else(|| not_found(Thing::Variant, variant))?;
        Ok(VariantView::of(scan, v))
    }

    /// A variant's own setting from the roll page (FR-LIB-13): the open
    /// variant's or another's, one change to undo as Edit's are.
    fn variant_control(&mut self, scan: &ScanId, variant: &VariantId, control: Control, op: &Op, tx: &mut Tx) -> Result<Reply> {
        if control.spec().scope != Scope::Variant {
            return Err(CommandError::WrongScope { control, scope: control.spec().scope });
        }
        if self.offline.contains(scan) {
            return Err(CommandError::Offline { scan: scan.clone() });
        }
        let v = self.docs(scan)?.variants.iter().find(|v| &v.meta.id == variant).ok_or_else(|| not_found(Thing::Variant, variant))?;
        let look = controls::apply_variant(control, op, &v.look())?;
        self.change_variant(scan, variant, look, false, tx);
        self.variant_view(scan, variant).map(|variant| Reply::Variant { variant })
    }

    /// A variant's own settings changed by hand (its controls, the base
    /// eyedropper): one change to undo, then the variant's look as any.
    fn change_variant(&mut self, scan: &ScanId, variant: &VariantId, look: VariantLook, drag: bool, tx: &mut Tx) -> Reply {
        let Some(before) = self.variant_mut(scan, variant).map(|v| v.look()) else { return Reply::Nothing };
        if look == before {
            return Reply::Changed { frames: 0 };
        }
        let Some(history) = self.docs.get_mut(scan).and_then(|d| d.session(variant)).map(|s| &mut s.history) else { return Reply::Nothing };
        if drag {
            history.amend_variant(before, look);
        } else {
            history.record_variant(before, look);
        }
        self.set_look(scan, variant, look, tx);
        Reply::Changed { frames: self.docs.get(scan).map_or(0, |d| d.file.scan.frames.len() as u32) }
    }

    /// A variant's own settings set: every frame renders again, keeping its
    /// state, and the roll is analysed again (its base and levels).
    fn set_look(&mut self, scan: &ScanId, variant: &VariantId, look: VariantLook, tx: &mut Tx) {
        let Some(v) = self.variant_mut(scan, variant) else { return };
        v.set_look(look);
        tx.dirty.insert(DocRef::Variant { scan: scan.clone(), variant: variant.clone() });
        if self.open.as_ref() == Some(&(scan.clone(), variant.clone())) {
            self.variant_changed(tx);
        }
        tx.analyse(scan, variant);
        self.render_all(scan, variant, tx);
        self.refresh_summary(scan, tx);
    }

    /// The copied settings pasted onto frames of the open variant
    /// (FR-ROLL-02), in the groups given or the last ones.
    fn paste(&mut self, frames: &[FrameId], groups: Option<Vec<PasteGroup>>, tx: &mut Tx) -> Result<Reply> {
        let (_, _, from, _) = self.clipboard.clone().ok_or(CommandError::NothingCopied)?;
        let (scan, variant, docs) = self.open_docs()?;
        if self.offline.contains(scan) {
            return Err(CommandError::Offline { scan: scan.clone() });
        }
        let groups = groups.unwrap_or_else(|| self.paste_groups.clone());
        let v = docs.variants.iter().find(|v| &v.meta.id == variant).expect("open variant exists");
        let mut changes = Vec::new();
        for id in frames {
            let to = v.frame(id).ok_or_else(|| not_found(Thing::Frame, id))?;
            let next = controls::paste(&from, to, &groups);
            if next != *to {
                changes.push((id.clone(), next));
            }
        }
        let record = frames.first().map_or(Record::Not, |id| Record::From((id.clone(), v.frame(id).expect("found above").clone())));
        let (scan, variant) = (scan.clone(), variant.clone());
        if self.paste_groups != groups {
            self.paste_groups = groups;
            tx.events.extend(self.clipboard_event());
        }
        let n = self.change_frames(&scan, &variant, changes, record, tx);
        Ok(Reply::Changed { frames: n })
    }

    /// Frames of the open variant back on their detected corners (FR-GEO-01):
    /// placed corners go, and `change_frames` gives them the detection's.
    fn detect_again(&mut self, frames: &[FrameId], tx: &mut Tx) -> Result<Reply> {
        let (scan, variant, docs) = self.open_docs()?;
        if self.offline.contains(scan) {
            return Err(CommandError::Offline { scan: scan.clone() });
        }
        let v = docs.variants.iter().find(|v| &v.meta.id == variant).expect("open variant exists");
        let mut changes = Vec::new();
        for id in frames {
            let edit = v.frame(id).ok_or_else(|| not_found(Thing::Frame, id))?;
            if edit.geometry.corners.is_some_and(|c| c.origin == CornerOrigin::Placed) {
                let mut next = edit.clone();
                next.geometry.corners = None;
                changes.push((id.clone(), next));
            }
        }
        let record = changes.first().map_or(Record::Not, |(id, _)| Record::From((id.clone(), v.frame(id).expect("found above").clone())));
        let (scan, variant) = (scan.clone(), variant.clone());
        let n = self.change_frames(&scan, &variant, changes, record, tx);
        Ok(Reply::Changed { frames: n })
    }

    fn undo(&mut self, frame: &FrameId, undo: bool, tx: &mut Tx) -> Result<Reply> {
        let (scan, variant, docs) = self.open_docs()?;
        if self.offline.contains(scan) {
            return Err(CommandError::Offline { scan: scan.clone() });
        }
        if docs.file.scan.frames.iter().all(|f| &f.id != frame) {
            return Err(not_found(Thing::Frame, frame));
        }
        let key = (scan.clone(), variant.clone());
        let history = &mut self.docs.get_mut(&key.0).and_then(|d| d.session(&key.1)).ok_or(CommandError::NoOpenScan)?.history;
        match if undo { history.undo(frame) } else { history.redo(frame) } {
            None => Ok(Reply::Nothing),
            Some(Step::Frames(changes)) => Ok(Reply::Changed { frames: self.change_frames(&key.0, &key.1, changes, Record::Not, tx) }),
            Some(Step::Variant(look)) => {
                self.set_look(&key.0, &key.1, look, tx);
                Ok(Reply::Changed { frames: self.docs.get(&key.0).map_or(0, |d| d.file.scan.frames.len() as u32) })
            }
        }
    }

    /// Write new settings for frames of the open variant, and everything that
    /// follows: the history, revisions, events, saving, rendering, and the
    /// roll levels when skips changed. `record` says how the history takes
    /// the change.
    fn change_frames(&mut self, scan: &ScanId, variant: &VariantId, changes: Vec<(FrameId, FrameEdit)>, record: Record, tx: &mut Tx) -> u32 {
        if changes.is_empty() {
            return 0;
        }
        // Corners not placed by hand are the detection's, whatever an undo
        // brings back (FR-GEO-01).
        let changes: Vec<(FrameId, FrameEdit)> = changes
            .into_iter()
            .map(|(id, mut edit)| {
                if let Some(&corners) = self.docs.get(scan).and_then(|d| d.detections.get(&id)) {
                    edit.geometry.take_detected(corners);
                }
                (id, edit)
            })
            .collect();
        let docs = self.docs.get_mut(scan).expect("open");
        let v = docs.variants.iter_mut().find(|v| &v.meta.id == variant).expect("open");
        let mut recorded = Vec::with_capacity(changes.len());
        // Skipping, and the geometry, change the base and the roll levels.
        let mut reanalyse = false;
        for (id, edit) in changes {
            let slot = v.frame_mut(&id).expect("conformed");
            reanalyse |= slot.is_skipped() != edit.is_skipped() || slot.geometry != edit.geometry;
            recorded.push((id, std::mem::replace(slot, edit.clone()), edit));
        }
        let session = docs.session(variant).expect("open");
        match &record {
            Record::Not => {}
            Record::From((from, edit)) => session.history.record(Some((from, edit)), &recorded),
            Record::Drag((from, edit)) => session.history.amend(Some((from, edit)), &recorded),
        }
        let mut views = Vec::new();
        for (id, _, _) in &recorded {
            self.new_rev(scan, variant, id);
            views.push(self.frame_view(scan, variant, id).expect("exists"));
        }
        tx.events.push(Event::FramesChanged { frames: views });
        tx.render(scan, variant, recorded.iter().map(|(id, _, _)| id.clone()));
        if reanalyse {
            tx.analyse(scan, variant);
        }
        tx.dirty.insert(DocRef::Variant { scan: scan.clone(), variant: variant.clone() });
        self.refresh_summary(scan, tx);
        recorded.len() as u32
    }

    fn variant_mut(&mut self, scan: &ScanId, variant: &VariantId) -> Option<&mut Variant> {
        self.docs.get_mut(scan)?.variants.iter_mut().find(|v| &v.meta.id == variant)
    }

    /// A frame's revision in a variant, given it the first time it's asked
    /// for.
    fn rev(&mut self, scan: &ScanId, variant: &VariantId, frame: &FrameId) -> Option<u64> {
        let next = &mut self.next_rev;
        let revs = &mut self.docs.get_mut(scan)?.session(variant)?.revs;
        Some(*revs.entry(frame.clone()).or_insert_with(|| {
            *next += 1;
            *next
        }))
    }

    /// A new revision of a frame in a variant: its settings or its look
    /// changed, and its next render carries it.
    fn new_rev(&mut self, scan: &ScanId, variant: &VariantId, frame: &FrameId) {
        let Some(session) = self.docs.get_mut(scan).and_then(|d| d.session(variant)) else { return };
        self.next_rev += 1;
        session.revs.insert(frame.clone(), self.next_rev);
    }

    /// Where previews render, from the preference and the GPU.
    fn preview_mode(&self) -> PreviewMode {
        preview::mode(self.prefs.preview, &self.gpu)
    }

    fn frame_view(&mut self, scan: &ScanId, variant: &VariantId, frame: &FrameId) -> Option<FrameView> {
        let rev = self.rev(scan, variant, frame)?;
        let docs = self.docs.get(scan)?;
        let history = docs.sessions.get(variant).map(|s| &s.history);
        let f = docs.file.scan.frames.iter().find(|f| &f.id == frame)?;
        let v = docs.variants.iter().find(|v| &v.meta.id == variant)?;
        let edit = v.frame(frame)?.clone();
        let density = self.source(scan).map(|s| v.look().density_digest(&edit, s.flat.as_deref(), &s.optics)).unwrap_or_default();
        let edit_geometry = edit.geometry.clone();
        let controls = controls::frame_values(&edit, &self.frame_rules(scan, variant, frame)?);
        Some(FrameView {
            id: f.id.clone(),
            index: f.index,
            file: f.file.clone(),
            steps: self.prefs.steps.read(edit.lab),
            edit,
            rev,
            can_undo: history.is_some_and(|h| h.can_undo(frame)),
            can_redo: history.is_some_and(|h| h.can_redo(frame)),
            stats: docs.stats(variant, frame).cloned(),
            layout: self.layout(scan, frame, &edit_geometry),
            density,
            controls,
            missing: docs.missing.contains(frame),
        })
    }

    /// What a frame's settings read and change by: its film, the levels of
    /// its last render, and its scan's mirror.
    fn frame_rules(&self, scan: &ScanId, variant: &VariantId, frame: &FrameId) -> Option<controls::Context> {
        let docs = self.docs.get(scan)?;
        let v = docs.variants.iter().find(|v| &v.meta.id == variant)?;
        Some(controls::Context {
            film: v.meta.film_type,
            rendered_levels: docs.stats(variant, frame).and_then(|s| s.levels),
            mirrored: docs.file.scan.optics(docs.file.roll.format).mirrored,
        })
    }

    /// A frame's layout, once its capture's size is known.
    fn layout(&self, scan: &ScanId, frame: &FrameId, geometry: &halid_core::Geometry) -> Option<halid_core::geometry::FrameLayout> {
        let detected = self.docs.get(scan)?.detections.get(frame).copied().flatten();
        Some(self.resolve(scan, frame, geometry)?.layout(detected.as_ref()))
    }

    /// A frame's geometry resolved against its capture, once its size is known.
    fn resolve(&self, scan: &ScanId, frame: &FrameId, geometry: &halid_core::Geometry) -> Option<halid_core::geometry::Resolved> {
        let [w, h] = *self.docs.get(scan)?.captures.get(frame)?;
        Some(geometry.resolve([w as f64, h as f64], self.source(scan)?.optics))
    }

    fn scan_snapshot(&mut self) -> Option<ScanSnapshot> {
        let (scan, variant) = self.open.clone()?;
        let ids: Vec<FrameId> = self.docs.get(&scan)?.file.scan.frame_ids().cloned().collect();
        let frames = ids.iter().map(|id| self.frame_view(&scan, &variant, id)).collect::<Option<Vec<_>>>()?;
        let docs = self.docs.get(&scan)?;
        let v = docs.variants.iter().find(|v| v.meta.id == variant)?;
        Some(ScanSnapshot {
            roll: self.roll_of(&scan).ok()?,
            scan: docs.file.scan.clone(),
            variant: VariantView::of(&scan, v),
            frames,
            frames_per_strip: docs.file.roll.format.frames_per_strip(),
            offline: self.offline.contains(&scan),
            kept_at: docs.kept_at.clone(),
        })
    }

    fn variant_changed(&self, tx: &mut Tx) {
        let Some((scan, variant)) = &self.open else { return };
        if let Some(v) = self.docs.get(scan).and_then(|d| d.variants.iter().find(|v| &v.meta.id == variant)) {
            tx.events.push(Event::VariantChanged { variant: VariantView::of(scan, v) });
        }
    }

    /// Every frame of a variant changes its look (a new base, levels or film
    /// type): new revisions, and renders of them all. The open variant's
    /// frames go to the UI again.
    fn render_all(&mut self, scan: &ScanId, variant: &VariantId, tx: &mut Tx) {
        let ids: Vec<FrameId> = self.docs.get(scan).map(|d| d.file.scan.frame_ids().cloned().collect()).unwrap_or_default();
        for id in &ids {
            self.new_rev(scan, variant, id);
        }
        if self.open.as_ref() == Some(&(scan.clone(), variant.clone())) {
            let views = ids.iter().filter_map(|id| self.frame_view(scan, variant, id)).collect();
            tx.events.push(Event::FramesChanged { frames: views });
        }
        tx.render(scan, variant, ids);
    }

    /// What a scan renders from: its folder, the flat-field of its own copy
    /// of its setup, and its optics. A flat-field file that is missing is
    /// left out until it is found again.
    fn source(&self, scan: &ScanId) -> Option<Source> {
        let docs = self.docs.get(scan)?;
        let flat = docs.file.scan.setup.as_ref().and_then(|s| s.flat_field.clone()).map(PathBuf::from).filter(|f| !self.flat_missing(f));
        let optics = docs.file.scan.optics(docs.file.roll.format);
        Some(Source { folder: self.folder(scan)?, flat, optics })
    }

    fn analyse_effect(&self, scan: &ScanId, variant: &VariantId) -> Option<Effect> {
        let docs = self.docs.get(scan)?;
        let v = docs.variants.iter().find(|v| &v.meta.id == variant)?;
        let frames = docs
            .file
            .scan
            .frames
            .iter()
            .map(|f| {
                let edit = v.frame(&f.id).expect("conformed");
                AnalyseFrame { frame: f.id.clone(), file: f.file.clone(), geometry: edit.geometry.clone(), skipped: edit.is_skipped() }
            })
            .collect();
        Some(Effect::Analyse { scan: scan.clone(), variant: variant.clone(), source: self.source(scan)?, look: v.look(), frames })
    }

    fn render_effect(&self, scan: &ScanId, variant: &VariantId, ids: &BTreeSet<FrameId>) -> Option<Effect> {
        let docs = self.docs.get(scan)?;
        let v = docs.variants.iter().find(|v| &v.meta.id == variant)?;
        let source = self.source(scan)?;
        let (look, lab) = (v.look(), self.prefs.lab);
        let frames = docs
            .file
            .scan
            .frames
            .iter()
            .filter(|f| ids.contains(&f.id))
            .map(|f| {
                let edit = v.frame(&f.id).expect("conformed").clone();
                let rev = docs.sessions.get(variant).and_then(|s| s.revs.get(&f.id)).copied().unwrap_or_default();
                let digest = look.digest(&edit, &lab, source.flat.as_deref(), &source.optics);
                RenderFrame { frame: f.id.clone(), index: f.index, file: f.file.clone(), rev, edit, look: digest }
            })
            .collect();
        Some(Effect::Render { scan: scan.clone(), variant: variant.clone(), source, look, lab, frames })
    }

    /// Rebuild a scan's cached summary in the library (§9.6).
    fn refresh_summary(&mut self, scan: &ScanId, tx: &mut Tx) {
        let Some(docs) = self.docs.get(scan) else { return };
        let Some(source) = self.source(scan) else { return };
        let summary = ScanSummary::of(&docs.file.scan, &docs.variants, &self.prefs.lab, source.flat.as_deref(), &source.optics);
        let Some(roll) = self.rolls.iter_mut().find(|r| r.scans.iter().any(|s| &s.id == scan)) else { return };
        let entry = roll.scans.iter_mut().find(|s| &s.id == scan).expect("found above");
        if entry.summary.as_ref() != Some(&summary) {
            entry.summary = Some(summary);
            let id = roll.meta.id.clone();
            tx.roll(&id);
        }
    }

    // ---- facts --------------------------------------------------------------

    fn fact(&mut self, fact: Fact, tx: &mut Tx) -> Result<Reply> {
        match fact {
            Fact::ScanLoaded { scan, file, variants, files } => {
                self.scan_entry(&scan).ok_or_else(|| not_found(Thing::Scan, &scan))?;
                self.load(&scan, *file, variants, tx);
                self.take_files(&scan, &files, tx);
                Ok(Reply::Done)
            }
            Fact::KeptAt { scan, at } => {
                if let Some(docs) = self.docs.get_mut(&scan).filter(|d| d.kept_at != at) {
                    docs.kept_at = at.clone();
                    tx.events.push(Event::ScanKeptAt { scan, at });
                }
                Ok(Reply::Done)
            }
            Fact::DestinationChecked { folder, writable } => {
                self.writable.insert(folder, writable);
                Ok(Reply::Done)
            }
            Fact::ExportFrameStarted { job, frame } => {
                if self.exports.started(job, &frame) {
                    self.queue_changed(Default::default(), tx);
                }
                Ok(Reply::Done)
            }
            Fact::ExportFrameEnded { job, frame, outcome } => {
                if let Some(next) = self.exports.ended(job, &frame, outcome) {
                    self.queue_changed(next, tx);
                }
                Ok(Reply::Done)
            }
            Fact::Relink { scan, chosen, others } => self.relink(&scan, *chosen, others, tx),
            Fact::ScanUnavailable { scan } => {
                self.scan_entry(&scan).ok_or_else(|| not_found(Thing::Scan, &scan))?;
                self.gone_offline(&scan, tx);
                Ok(Reply::Done)
            }
            Fact::FoldersChecked { folders } => {
                for FolderCheck { scan, there } in folders {
                    self.folder_checked(&scan, there, tx);
                }
                Ok(Reply::Done)
            }
            // Its folder is there: not offline, and not opened either.
            Fact::ScanUnreadable { scan, problem } => {
                self.scan_entry(&scan).ok_or_else(|| not_found(Thing::Scan, &scan))?;
                if self.offline.remove(&scan) {
                    tx.events.push(Event::ScanStatus { scan: scan.clone(), offline: false });
                    tx.view = true;
                }
                self.unreadable.insert(scan, problem);
                Ok(Reply::Done)
            }
            Fact::Restored { files } => {
                tx.events.push(Event::Restored { files });
                Ok(Reply::Done)
            }
            Fact::Import(f) => self.import(*f, tx),
            Fact::FlatsChecked { flats } => {
                self.flats_checked(flats, tx);
                Ok(Reply::Done)
            }
            Fact::SaveFailed { doc, error } => {
                tx.events.push(Event::SaveFailed { doc, error });
                Ok(Reply::Done)
            }
            Fact::Analysed { scan, variant, base, roll } => {
                let Some(v) = self.variant_mut(&scan, &variant) else { return Ok(Reply::Nothing) };
                let mut changed = false;
                if v.base.mode == BaseMode::Auto && base.is_some() && v.base.rgb != base {
                    v.base.rgb = base;
                    changed = true;
                }
                if v.levels.roll != roll {
                    v.levels.roll = roll;
                    changed = true;
                }
                if !changed {
                    return Ok(Reply::Done);
                }
                tx.dirty.insert(DocRef::Variant { scan: scan.clone(), variant: variant.clone() });
                if self.open.as_ref() == Some(&(scan.clone(), variant.clone())) {
                    self.variant_changed(tx);
                }
                self.render_all(&scan, &variant, tx);
                self.refresh_summary(&scan, tx);
                Ok(Reply::Done)
            }
            Fact::FrameRead { scan, frame, error } => {
                let Some(imp) = self.importing.get_mut(&scan) else { return Ok(Reply::Done) };
                if !imp.frames.contains(&frame) || !imp.read.insert(frame.clone()) {
                    return Ok(Reply::Done);
                }
                if error.is_some() {
                    let file = self.docs.get(&scan).and_then(|d| d.file.scan.frames.iter().find(|f| f.id == frame)).map(|f| f.file.clone());
                    imp.failed.push(file.unwrap_or_else(|| frame.to_string()));
                    imp.unreadable.insert(frame);
                }
                self.import_progress(&scan, tx);
                Ok(Reply::Done)
            }
            Fact::FrameDetected { scan, frame, corners } => {
                self.detected(scan, frame, corners, tx);
                Ok(Reply::Done)
            }
            Fact::NeutralSampled { scan, variant, frame, n, apply } => {
                let v = self.variant_mut(&scan, &variant).ok_or_else(|| not_found(Thing::Variant, &variant))?;
                if v.meta.film_type == FilmType::Bw {
                    return Err(CommandError::Inactive { control: LabControl::C });
                }
                let edit = v.frame(&frame).ok_or_else(|| not_found(Thing::Frame, &frame))?.clone();
                let lab = controls::neutral(edit.lab, n, &self.prefs.lab);
                if !apply {
                    return Ok(Reply::NeutralPicked { steps: self.prefs.steps.read(lab) });
                }
                let mut next = edit.clone();
                next.set_lab(lab);
                let changes = if next == edit { Vec::new() } else { vec![(frame.clone(), next)] };
                Ok(Reply::Changed { frames: self.change_frames(&scan, &variant, changes, Record::From((frame, edit)), tx) })
            }
            Fact::BaseSampled { scan, variant, frame, on, base, apply } => {
                if !apply {
                    return Ok(Reply::BaseProbed { on, base });
                }
                let (Surface::Rebate, Some(base)) = (on, base) else { return Err(CommandError::NotOnRebate { on }) };
                let docs = self.docs.get(&scan).ok_or_else(|| not_found(Thing::Scan, &scan))?;
                let index = docs.file.scan.frames.iter().find(|f| f.id == frame).ok_or_else(|| not_found(Thing::Frame, &frame))?.index;
                let v = docs.variants.iter().find(|v| v.meta.id == variant).ok_or_else(|| not_found(Thing::Variant, &variant))?;
                // Manual, sampled from that frame, for every frame (FR-CONV-03).
                let look = VariantLook { base: BaseSettings { mode: BaseMode::Manual, rgb: Some(base), frame: Some(index) }, ..v.look() };
                Ok(self.change_variant(&scan, &variant, look, false, tx))
            }
            Fact::Rendered { scan, variant, frame, rev, stats, capture } => {
                if let Some(imp) = self.importing.get_mut(&scan) {
                    if imp.frames.contains(&frame) && imp.rendered.insert(frame.clone()) {
                        self.import_progress(&scan, tx);
                    }
                }
                let Some(docs) = self.docs.get_mut(&scan) else { return Ok(Reply::Done) };
                let new_capture = docs.captures.insert(frame.clone(), capture) != Some(capture);
                let Some(session) = docs.session(&variant) else { return Ok(Reply::Done) };
                // A render of an older revision is superseded: a newer one is coming.
                if session.revs.get(&frame).is_some_and(|&current| rev < current) {
                    return Ok(Reply::Done);
                }
                session.stats.insert(frame.clone(), stats.clone());
                if self.open.as_ref() == Some(&(scan.clone(), variant.clone())) {
                    // The first render tells the frame's size: its layout follows.
                    if new_capture {
                        if let Some(view) = self.frame_view(&scan, &variant, &frame) {
                            tx.events.push(Event::FramesChanged { frames: vec![view] });
                        }
                    }
                    tx.events.push(Event::FrameRendered { frame, rev, stats });
                }
                Ok(Reply::Done)
            }
        }
    }

    /// A frame found on its capture (FR-GEO-01): remembered, and written
    /// into the frame in every variant, except over corners placed by hand.
    /// Like the roll levels, it is not a change to undo.
    fn detected(&mut self, scan: ScanId, frame: FrameId, corners: Option<Corners>, tx: &mut Tx) {
        let Some(docs) = self.docs.get_mut(&scan) else { return };
        docs.detections.insert(frame.clone(), corners);
        let mut changed = Vec::new();
        for v in &mut docs.variants {
            // An accepted frame keeps the geometry it was accepted with: a
            // detection that comes later waits until the frame is changed
            // again, when `change_frames` takes it (§5.3).
            if v.frame_mut(&frame).is_some_and(|edit| edit.state != FrameState::Accepted && edit.geometry.take_detected(corners)) {
                changed.push(v.meta.id.clone());
            }
        }
        for variant in changed {
            self.new_rev(&scan, &variant, &frame);
            if self.open.as_ref() == Some(&(scan.clone(), variant.clone())) {
                let view = self.frame_view(&scan, &variant, &frame).expect("exists");
                tx.events.push(Event::FramesChanged { frames: vec![view] });
            }
            tx.render(&scan, &variant, [frame.clone()]);
            tx.dirty.insert(DocRef::Variant { scan: scan.clone(), variant });
            self.refresh_summary(&scan, tx);
        }
        if let Some(imp) = self.importing.get_mut(&scan).filter(|imp| imp.frames.contains(&frame)) {
            imp.detected.insert(frame.clone());
            if corners.is_some_and(|c| c.origin == CornerOrigin::Unsure) {
                imp.check.insert(frame);
            } else {
                imp.check.remove(&frame);
            }
            self.import_progress(&scan, tx);
        }
    }

    fn import(&mut self, f: FolderImport, tx: &mut Tx) -> Result<Reply> {
        let FolderImport { path, mut files, target, setup, scan_date, state } = f;
        // The setup's flat-field is not a frame, when it is in the folder (FR-IMP-06).
        if let Some(flat) = setup.as_ref().and_then(|s| s.flat.as_deref()) {
            files.retain(|f| path.join(&f.name) != flat);
        }
        match state {
            FolderState::Saved { scan } => return self.adopt(path, *scan, &files, tx),
            // Nothing is written over what can't be read (NFR-REL-02).
            FolderState::Unreadable { problem } => return Err(CommandError::UnreadableState { problem }),
            FolderState::Fresh => {}
        }
        if files.is_empty() {
            return Err(CommandError::EmptyFolder);
        }
        let existing = match &target {
            ImportTarget::ExistingRoll { roll } => Some(self.roll_index(roll)?),
            ImportTarget::NewRoll { .. } => None,
        };
        let scan_id = ScanId::generate(self.ids.as_mut());
        let names: Vec<String> = files.iter().map(|f| f.name.clone()).collect();
        let mut scan = Scan::new(scan_id.clone(), &names);
        // What each file is, to find it again if it's renamed (FR-DATA-07).
        scan.reconcile(&files);
        scan.scan_date = scan_date;
        // The scan keeps its own copy of its setup (FR-LENS-02).
        if let Some(setup) = setup.and_then(|d| self.use_setup(d, tx)) {
            scan.scan_setup_id = Some(setup.id.clone());
            scan.setup = Some(setup);
        }
        let entry = ScanEntry { id: scan_id.clone(), path, summary: None };
        let meta = match (target, existing) {
            (ImportTarget::NewRoll { mut meta }, _) => {
                meta.id = RollId::generate(self.ids.as_mut());
                meta.shot = halid_core::model::ShotDates::new(meta.shot.start, meta.shot.end);
                if meta.name.trim().is_empty() {
                    let (name, seq) = names::suggest(meta.stock.as_ref(), &meta.shot, &self.rolls);
                    meta.name = name;
                    meta.seq = meta.seq.or(seq);
                }
                if let Some(stock) = &meta.stock {
                    self.remember_stock(&stock.clone(), tx);
                }
                self.rolls.insert(0, RollEntry { meta: meta.clone(), scans: vec![entry], pick: Some(Pick { scan: scan_id.clone(), variant: VariantId::first() }) });
                meta
            }
            (ImportTarget::ExistingRoll { .. }, Some(i)) => {
                self.rolls[i].scans.push(entry);
                self.rolls[i].meta.clone()
            }
            (ImportTarget::ExistingRoll { .. }, None) => unreachable!("checked above"),
        };
        let film = meta.stock.as_ref().map(|s| s.process.film_type()).unwrap_or(FilmType::C41);
        let variant = Variant::new(VariantMeta { id: VariantId::first(), name: "default".into(), film_type: film, bw_source: Default::default() }, &scan);
        let roll = meta.id.clone();
        self.docs.insert(scan_id.clone(), ScanDocs::new(ScanFile::new(scan, meta), vec![variant]));
        tx.dirty.insert(DocRef::Scan { scan: scan_id.clone() });
        tx.dirty.insert(DocRef::Variant { scan: scan_id.clone(), variant: VariantId::first() });
        tx.analyse(&scan_id, &VariantId::first());
        tx.roll(&roll);
        self.refresh_summary(&scan_id, tx);
        self.track_import(&scan_id, tx);
        Ok(Reply::Imported { roll, scan: scan_id })
    }

    /// Import a folder that carries its own state (FR-LIB-12): the scan
    /// keeps its ID, frames and variants, and joins its roll, which comes
    /// back with the folder's copy of its metadata if the library doesn't
    /// have it. The import's target doesn't apply: the folder knows its roll.
    fn adopt(&mut self, path: PathBuf, existing: ExistingScan, files: &[RawFile], tx: &mut Tx) -> Result<Reply> {
        let ExistingScan { file, variants } = existing;
        let scan = file.scan.id.clone();
        if self.scan_entry(&scan).is_some() {
            return Err(CommandError::AlreadyInLibrary { scan });
        }
        let roll = file.roll.id.clone();
        let entry = ScanEntry { id: scan.clone(), path, summary: None };
        match self.rolls.iter().position(|r| r.meta.id == roll) {
            Some(i) => self.rolls[i].scans.push(entry),
            None => {
                if let Some(stock) = file.roll.stock.clone() {
                    self.remember_stock(&stock, tx);
                }
                self.rolls.insert(0, RollEntry { meta: file.roll.clone(), scans: vec![entry], pick: None });
            }
        }
        self.load(&scan, file, variants, tx);
        self.take_files(&scan, files, tx);
        let i = self.roll_index(&roll).expect("added above");
        if self.rolls[i].pick.is_none() {
            let first = self.docs[&scan].variants[0].meta.id.clone();
            self.rolls[i].pick = Some(Pick { scan: scan.clone(), variant: first });
        }
        // Its previews are made at import too (§9.4). Analysing reads every
        // frame, which the import's progress counts.
        let ids: Vec<VariantId> = self.docs[&scan].variants.iter().map(|v| v.meta.id.clone()).collect();
        for variant in ids {
            tx.analyse(&scan, &variant);
            self.render_all(&scan, &variant, tx);
        }
        tx.roll(&roll);
        self.track_import(&scan, tx);
        Ok(Reply::Imported { roll, scan })
    }

    /// Take a scan's files as read from its folder: its variants in display
    /// order, conformed to its frames, with a first one if it has none.
    fn load(&mut self, scan: &ScanId, mut file: ScanFile, variants: Vec<Variant>, tx: &mut Tx) {
        // A scan from before schema v3 has no copy of its setup: it takes the
        // library's setup of that ID, as it is now.
        if file.scan.setup.is_none() {
            if let Some(setup) = file.scan.scan_setup_id.as_ref().and_then(|id| self.setups.iter().find(|s| &s.id == id)) {
                file.scan.setup = Some(setup.clone());
                tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
            }
        }
        let mut variants = order_variants(variants, self.scan_entry(scan).and_then(|(_, e)| e.summary.as_ref()));
        if variants.is_empty() {
            let film = file.roll.stock.as_ref().map(|s| s.process.film_type()).unwrap_or_default();
            variants.push(Variant::new(VariantMeta { id: VariantId::first(), name: "default".into(), film_type: film, bw_source: Default::default() }, &file.scan));
            tx.dirty.insert(DocRef::Variant { scan: scan.clone(), variant: VariantId::first() });
        }
        for v in &mut variants {
            if v.conform(&file.scan) {
                tx.dirty.insert(DocRef::Variant { scan: scan.clone(), variant: v.meta.id.clone() });
            }
        }
        self.docs.insert(scan.clone(), ScanDocs::new(file, variants));
        self.unreadable.remove(scan);
        if self.offline.remove(scan) {
            tx.events.push(Event::ScanStatus { scan: scan.clone(), offline: false });
            tx.view = true;
        }
        self.sync_roll_copy(scan, tx);
        self.refresh_summary(scan, tx);
    }

    /// A scan's folder, looked for again (FR-LIB-11): one gone puts its
    /// scan offline; one back brings it online, its files written back when
    /// the core has them (they're newer than the folder's), or read again.
    fn folder_checked(&mut self, scan: &ScanId, there: bool, tx: &mut Tx) {
        let Some(folder) = self.folder(scan) else { return };
        match (there, self.offline.contains(scan), self.docs.contains_key(scan)) {
            (true, true, true) => self.scan_available(scan, tx),
            (true, true, false) => tx.effects.push(Effect::ReadScan { scan: scan.clone(), folder }),
            (false, false, _) => self.gone_offline(scan, tx),
            _ => {}
        }
    }

    fn gone_offline(&mut self, scan: &ScanId, tx: &mut Tx) {
        if self.offline.insert(scan.clone()) {
            tx.events.push(Event::ScanStatus { scan: scan.clone(), offline: true });
            tx.view = true;
        }
    }

    /// Match a loaded scan's frames to the RAW files its folder holds now
    /// (FR-DATA-07): a renamed file is found again, and its frame renders
    /// from it; a gone one leaves its frame, shown as missing.
    fn take_files(&mut self, scan: &ScanId, files: &[RawFile], tx: &mut Tx) {
        let Some(docs) = self.docs.get_mut(scan) else { return };
        let found = docs.file.scan.reconcile(files);
        let missing: BTreeSet<FrameId> = found.missing.into_iter().collect();
        let gone_or_back = missing != docs.missing;
        docs.missing = missing;
        if found.changed {
            tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
        }
        if found.renamed.is_empty() && !gone_or_back {
            return;
        }
        let variants: Vec<VariantId> = docs.variants.iter().map(|v| v.meta.id.clone()).collect();
        for variant in variants {
            tx.analyse(scan, &variant);
            self.render_all(scan, &variant, tx);
        }
    }

    // ---- finishing ------------------------------------------------------------

    /// Turn what the input changed into events and effects.
    fn finish(&mut self, tx: &mut Tx) {
        let changed: Vec<RollEntry> = tx.rolls.iter().filter_map(|id| self.rolls.iter().find(|r| &r.meta.id == id).cloned()).collect();
        if !changed.is_empty() {
            tx.events.push(Event::RollsChanged { rolls: changed });
            tx.view = true;
        }
        if !tx.removed.is_empty() {
            tx.events.push(Event::RollsRemoved { rolls: std::mem::take(&mut tx.removed) });
            tx.view = true;
        }
        if tx.view {
            let offline = &self.offline;
            let view = query::view(&self.rolls, &|s: &ScanId| offline.contains(s), &self.query);
            if self.last_view.as_ref() != Some(&view) {
                tx.events.push(Event::LibraryView { view: view.clone() });
                self.last_view = Some(view);
            }
        }
        for (folder, scan, variant) in std::mem::take(&mut tx.deleted) {
            tx.effects.push(Effect::DeleteVariant { folder, scan, variant });
        }
        for doc in std::mem::take(&mut tx.dirty) {
            if self.has_document(&doc) {
                tx.effects.push(Effect::Write { doc });
            }
        }
        for (scan, variant) in std::mem::take(&mut tx.analyses) {
            tx.effects.extend(self.analyse_effect(&scan, &variant));
        }
        for ((scan, variant), frames) in std::mem::take(&mut tx.renders) {
            tx.effects.extend(self.render_effect(&scan, &variant, &frames));
        }
        // The setups, and how much they're used, as the library now has them.
        if tx.setups || !tx.rolls.is_empty() {
            let views = self.setup_views();
            if views != self.last_setups {
                self.last_setups = views.clone();
                tx.events.push(Event::Setups { setups: views });
            }
        }
        self.check_new_flats(tx);
    }

    /// A document's current content.
    /// A document as the core has it now: what the shell writes for an
    /// [`Effect::Write`]. `None` once it's gone (a scan removed from the
    /// library, a variant deleted).
    pub fn document(&self, doc: &DocRef) -> Option<Doc> {
        Some(match doc {
            DocRef::Library => Doc::Library { file: LibraryFile::new(self.rolls.clone()) },
            DocRef::CustomStocks => Doc::CustomStocks { file: StocksFile { schema_version: CONFIG_SCHEMA_VERSION, stocks: self.custom_stocks.clone() } },
            DocRef::Setups => Doc::Setups { file: SetupsFile { schema_version: CONFIG_SCHEMA_VERSION, setups: self.setups.clone() } },
            DocRef::Preferences => Doc::Preferences { file: PreferencesFile { schema_version: PREFERENCES_SCHEMA_VERSION, preferences: self.prefs.clone() } },
            DocRef::Scan { scan } => Doc::Scan { folder: self.folder(scan)?, file: Box::new(self.docs.get(scan)?.file.clone()) },
            DocRef::Variant { scan, variant } => Doc::Variant {
                folder: self.folder(scan)?,
                scan: scan.clone(),
                variant: self.docs.get(scan)?.variants.iter().find(|v| &v.meta.id == variant)?.clone(),
            },
        })
    }

    /// Whether there's a document to save, without making its content.
    fn has_document(&self, doc: &DocRef) -> bool {
        match doc {
            DocRef::Library | DocRef::CustomStocks | DocRef::Setups | DocRef::Preferences => true,
            DocRef::Scan { scan } => self.folder(scan).is_some() && self.docs.contains_key(scan),
            DocRef::Variant { scan, variant } => {
                self.folder(scan).is_some() && self.docs.get(scan).is_some_and(|d| d.variants.iter().any(|v| &v.meta.id == variant))
            }
        }
    }
}

/// A scan's variants in display order: the library's order when it knows
/// them, then `default`, then the rest by ID.
fn order_variants(mut variants: Vec<Variant>, summary: Option<&ScanSummary>) -> Vec<Variant> {
    let known: BTreeMap<VariantId, usize> = summary.map(|s| s.variants.iter().enumerate().map(|(i, v)| (v.id.clone(), i)).collect()).unwrap_or_default();
    variants.sort_by_key(|v| (known.get(&v.meta.id).copied().unwrap_or(usize::MAX), v.meta.id != VariantId::first(), v.meta.id.clone()));
    variants
}
