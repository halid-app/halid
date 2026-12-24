//! The app's state and the one function that changes it; a refused command changes nothing.

mod analysis;
mod edit;
mod elsewhere;
mod export;
mod find;
mod import;
mod library;
mod presets;
mod queries;
mod recipes;
mod relink;
mod setups;
mod variants;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

use halid_core::edges::Edges;
use halid_core::geometry::Corners;
use halid_core::model::{
    ExportPreset, ExportPresetsFile, FrameEdit, FrameId, IdSource, KeyMapFile, KeyOverride,
    LibraryFile, Pick, Preferences, PreferencesFile, RawFile, Recipe, RecipesFile, RollEntry,
    RollId, ScanEntry, ScanFile, ScanFrame, ScanId, ScanSetup, SetupsFile, Stock, StocksFile,
    Variant, VariantId, VariantLook, CONFIG_SCHEMA_VERSION, KEYMAP_SCHEMA_VERSION,
    PREFERENCES_SCHEMA_VERSION,
};

use crate::contract::*;
use crate::controls::{self, Control, PasteGroup};
use crate::history::History;
use crate::names;
use crate::preview;
use crate::query::{self, LibraryQuery, LibraryView};
use crate::suggest;
use crate::template::Token;

/// A loaded scan folder; what's learned this session is here, so none of it outlives the scan.
#[derive(Clone, Debug)]
struct ScanDocs {
    file: ScanFile,
    variants: Vec<Variant>,
    /// Frames whose RAW file is gone, as the folder was last read (FR-DATA-07).
    missing: BTreeSet<FrameId>,
    /// Where its state is kept when its folder can't take it (FR-DATA-02).
    kept_at: Option<PathBuf>,
    /// Each frame's capture size, from its renders: what lays out its overlays.
    captures: HashMap<FrameId, [u32; 2]>,
    /// Each frame's latest detection: its corners unless placed by hand (FR-GEO-01).
    detections: HashMap<FrameId, Option<Corners>>,
    /// Frames whose rebate clips in the RAW, as their latest detection found (§4).
    base_clips: BTreeSet<FrameId>,
    /// What corners moved by hand are fitted to (FR-GEO-09).
    edges: HashMap<FrameId, Edges>,
    /// Frames whose RAW file couldn't be read, as the last analysis found (NFR-REL-03).
    unread: HashMap<FrameId, FileProblem>,
    sessions: HashMap<VariantId, Session>,
    /// Its files as last read or written here (FR-DATA-09).
    stamps: Stamps,
}

#[derive(Clone, Debug, Default)]
struct Session {
    history: History,
    revs: HashMap<FrameId, u64>,
    stats: HashMap<FrameId, RenderStats>,
    /// Frames whose last render failed, until one succeeds (NFR-REL-03).
    failed: HashMap<FrameId, FileProblem>,
    /// Why the last analysis found no base and levels, if it didn't.
    analysis: Option<AnalysisProblem>,
    /// Of the analysis last asked for: what an older one reports is superseded.
    analysis_rev: u64,
    /// A frame teaching its run (FR-GEO-11), until the analysis that follows is done.
    lesson: Option<Lesson>,
}

/// The teaching frame's number, and the frames to check it placed again.
#[derive(Clone, Copy, Debug)]
struct Lesson {
    frame: u32,
    placed: u32,
}

impl ScanDocs {
    fn new(file: ScanFile, variants: Vec<Variant>) -> Self {
        Self {
            file,
            variants,
            missing: BTreeSet::new(),
            kept_at: None,
            captures: HashMap::new(),
            detections: HashMap::new(),
            base_clips: BTreeSet::new(),
            edges: HashMap::new(),
            unread: HashMap::new(),
            sessions: HashMap::new(),
            stamps: Stamps::default(),
        }
    }

    /// `None` for a variant the scan doesn't have: a late report on a deleted one leaves nothing.
    fn session(&mut self, variant: &VariantId) -> Option<&mut Session> {
        self.variants
            .iter()
            .any(|v| &v.meta.id == variant)
            .then(|| self.sessions.entry(variant.clone()).or_default())
    }

    fn stats(&self, variant: &VariantId, frame: &FrameId) -> Option<&RenderStats> {
        self.sessions.get(variant)?.stats.get(frame)
    }

    fn problem(&self, variant: &VariantId, frame: &FrameId) -> Option<FrameProblem> {
        if let Some(&problem) = self.unread.get(frame) {
            return Some(FrameProblem::Unreadable { problem });
        }
        let problem = *self.sessions.get(variant)?.failed.get(frame)?;
        Some(FrameProblem::NotRendered { problem })
    }

    /// Showing the camera's preview while its conversion is on the way: one that can't come isn't.
    fn converting(&self, variant: &VariantId, frame: &FrameId) -> bool {
        self.stats(variant, frame).is_none()
            && !self.missing.contains(frame)
            && self.problem(variant, frame).is_none()
    }

    fn analysis(&self, variant: &VariantId) -> Option<AnalysisProblem> {
        self.sessions.get(variant)?.analysis
    }

    fn variant_view(&self, scan: &ScanId, v: &Variant) -> VariantView {
        let clips = self.base_clips.len() as u32;
        VariantView::of(scan, v, self.analysis(&v.meta.id), clips)
    }

    fn variant(&self, id: &VariantId) -> Option<&Variant> {
        self.variants.iter().find(|v| &v.meta.id == id)
    }

    /// From the scan's own copy of its setup.
    fn flat_field(&self) -> Option<PathBuf> {
        self.file
            .scan
            .setup
            .as_ref()?
            .flat_field
            .as_ref()
            .map(PathBuf::from)
    }

    fn frame(&self, id: &FrameId) -> Result<&ScanFrame> {
        self.file
            .scan
            .frame(id)
            .ok_or_else(|| not_found(Thing::Frame, id))
    }

    fn rules(&self, v: &Variant, frame: &FrameId) -> controls::Context {
        controls::Context {
            film: v.meta.film_type,
            rendered_levels: self.stats(&v.meta.id, frame).and_then(|s| s.levels),
            optics: self.file.scan.optics(self.file.roll.format),
        }
    }

    /// Conformed to its scan's frames when loaded or made, a variant has settings for every one.
    fn edits<'a>(&'a self, v: &'a Variant) -> impl Iterator<Item = (&'a ScanFrame, &'a FrameEdit)> {
        self.file
            .scan
            .frames
            .iter()
            .map(move |f| (f, v.frame(&f.id).expect("conformed")))
    }
}

/// Kept with its session, so the roll page's undo brings it back with its frames' undo.
#[derive(Clone, Debug)]
struct Deleted {
    scan: ScanId,
    position: usize,
    variant: Variant,
    session: Session,
    /// The roll's pick before the delete.
    pick: Option<Pick>,
}

#[derive(Clone, Debug, Default)]
struct Deletions {
    undo: Vec<Deleted>,
    redo: Vec<Deleted>,
}

/// The folder being read, the latest asked for, and the last summed up, shown until another is.
#[derive(Default)]
struct ImportFolder {
    reading: Option<FolderRead>,
    listing: Option<FolderListing>,
}

struct FolderRead {
    rev: u64,
    view: FolderReading,
    settings: Option<FolderSettings>,
    beside: Vec<Neighbour>,
}

/// What goes on once a folder's state is set aside.
enum Aside {
    Import(Box<FolderImport>),
    StartOver {
        scan: ScanId,
        files: Vec<RawFile>,
    },
}

/// A command held until the shell has answered what it needs first.
struct Held {
    command: Command,
    /// Its folders are being looked for; what it needs next depends on which are there.
    looking: bool,
    /// What it needs next has been asked for.
    asked: bool,
    reads: BTreeSet<ScanId>,
    /// Its destination has been asked about, once its scans were read: the names are known then.
    checked: bool,
    destination: Option<PathBuf>,
    /// What was still to save, being saved.
    saving: bool,
}

impl Held {
    fn ready(&self) -> bool {
        self.asked
            && !self.looking
            && self.reads.is_empty()
            && self.checked
            && self.destination.is_none()
            && !self.saving
    }

    /// Takes what `fact` answers off what the command waits for; whether it answered any.
    fn answered(&mut self, fact: &Fact) -> bool {
        match fact {
            Fact::LookedFor { .. } => std::mem::take(&mut self.looking),
            Fact::ScanLoaded { scan, .. }
            | Fact::ScanUnavailable { scan, .. }
            | Fact::ScanUnreadable { scan, .. } => self.reads.remove(scan),
            Fact::DestinationChecked { folder, .. }
                if self.destination.as_ref() == Some(folder) =>
            {
                self.destination = None;
                true
            }
            Fact::SavedAll => std::mem::take(&mut self.saving),
            _ => false,
        }
    }
}

#[derive(Default)]
struct Needs {
    scans: Vec<ScanToLoad>,
}

/// One look at a time: on a share that doesn't answer each waits for its timeout (FR-LIB-11).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum FolderLook {
    #[default]
    Idle,
    UnderWay,
    Again,
}

struct FlatAsked {
    flat: PathBuf,
    folder: PathBuf,
    rev: u64,
    check: Option<FlatReport>,
}

#[derive(Clone, Debug, Default)]
struct Importing {
    frames: BTreeSet<FrameId>,
    read: BTreeSet<FrameId>,
    detected: BTreeSet<FrameId>,
    rendered: BTreeSet<FrameId>,
    /// Frames whose files couldn't be read, which count in every stage.
    unreadable: BTreeSet<FrameId>,
    failed: Vec<String>,
    /// The frames detection was unsure of.
    check: BTreeSet<FrameId>,
}

#[derive(Clone, Copy, Debug)]
enum Stage {
    Read,
    Detected,
    Rendered,
}

/// What one input changed, collected until [`Core::finish`].
#[derive(Default)]
struct Tx {
    events: Vec<Event>,
    effects: Vec<Effect>,
    /// Documents to save; setups and recipes among them go to the UI too.
    dirty: BTreeSet<DocRef>,
    rolls: BTreeSet<RollId>,
    removed: Vec<RollId>,
    view: bool,
    /// The import being set up may have changed: its scan setup, or its folder.
    import: bool,
    work: Work,
    /// The export presets changed, or the settings in use.
    presets: bool,
    /// The search for scans changed.
    find: bool,
}

impl Tx {
    fn roll(&mut self, roll: &RollId) {
        self.rolls.insert(roll.clone());
        self.dirty.insert(DocRef::Library);
    }

    fn analyse(&mut self, scan: &ScanId, variant: &VariantId) {
        self.work.analyses.insert((scan.clone(), variant.clone()));
    }

    fn render(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        frames: impl IntoIterator<Item = FrameId>,
    ) {
        let mut frames = frames.into_iter().peekable();
        if frames.peek().is_none() {
            return;
        }
        self.work
            .renders
            .entry((scan.clone(), variant.clone()))
            .or_default()
            .extend(frames);
    }
}

/// Analyses and renders, with the settings they have when they're sent.
#[derive(Default)]
struct Work {
    analyses: BTreeSet<(ScanId, VariantId)>,
    renders: BTreeMap<(ScanId, VariantId), BTreeSet<FrameId>>,
}

impl Work {
    fn add(&mut self, other: Work) {
        self.analyses.extend(other.analyses);
        for (key, frames) in other.renders {
            self.renders.entry(key).or_default().extend(frames);
        }
    }

    fn scans(&self) -> BTreeSet<&ScanId> {
        self.analyses
            .iter()
            .map(|(scan, _)| scan)
            .chain(self.renders.keys().map(|(scan, _)| scan))
            .collect()
    }

    /// The work of the scans `ready` takes, and the rest.
    fn split(self, ready: impl Fn(&ScanId) -> bool) -> (Work, Work) {
        let (analyses, waiting_analyses) =
            self.analyses.into_iter().partition(|(scan, _)| ready(scan));
        let (renders, waiting_renders) = self
            .renders
            .into_iter()
            .partition(|((scan, _), _)| ready(scan));
        (
            Work { analyses, renders },
            Work {
                analyses: waiting_analyses,
                renders: waiting_renders,
            },
        )
    }
}

enum Record {
    /// An undo or redo.
    Not,
    /// A change of its own, made from this frame, with its settings before.
    From((FrameId, FrameEdit)),
    /// As `From`, the cursor moving on to the other frame with it.
    Moved((FrameId, FrameEdit), FrameId),
    /// A step of a run, made from this frame: amending the change the run made.
    Run(RunId, (FrameId, FrameEdit)),
    /// Part of the change just recorded, undone with it.
    WithLatest,
}

pub struct Core {
    rolls: Vec<RollEntry>,
    docs: HashMap<ScanId, ScanDocs>,
    offline: query::Offline,
    /// Scans whose saved state can't be read (NFR-REL-02): they don't open until it can.
    unreadable: BTreeMap<ScanId, StateProblem>,
    custom_stocks: Vec<Stock>,
    setups: Vec<ScanSetup>,
    /// Flat-field files "Locate…" found elsewhere: the library's `locatedFlats`.
    located_flats: BTreeMap<String, String>,
    recipes: Vec<Recipe>,
    recipe_by_stock: BTreeMap<String, String>,
    export_presets: Vec<ExportPreset>,
    prefs: Preferences,
    keymap: Vec<KeyOverride>,
    query: LibraryQuery,
    last_view: Option<LibraryView>,
    /// The roll page's variant (FR-LIB-13), and its view as last sent.
    roll_variant: Option<Pick>,
    last_roll_variant: Option<VariantView>,
    open: Option<(ScanId, VariantId)>,
    deleted: Deletions,
    /// "Copy"'s frame, its number, and its settings then, as its controls read them (FR-ROLL-01).
    clipboard: Option<(FrameId, u32, FrameEdit, controls::Values)>,
    paste_groups: Vec<PasteGroup>,
    importing: BTreeMap<ScanId, Importing>,
    /// The search for scans under a folder (FR-LIB-15), and what it was last sent as.
    find: Option<find::Find>,
    last_find: Option<FindView>,
    /// The revision of the found folders being read to add.
    adding: Option<u64>,
    /// Scans whose files changed elsewhere while they had changes to save, oldest first, with what their files hold now (FR-DATA-09).
    elsewhere: Vec<(ScanId, BTreeMap<DocRef, Stamp>)>,
    /// The open scan's files being looked at, and the revision asked for.
    looking_saved: Option<(ScanId, u64)>,
    /// Scans being read again, to take what was saved elsewhere.
    reloading: BTreeSet<ScanId>,
    folder: ImportFolder,
    /// As chosen (FR-IMP-06), and what its steps were last told of it.
    import: ImportSetup,
    last_import: Option<ImportView>,
    flat_check: Option<FlatAsked>,
    /// What waits for a folder's state to be set aside ([`Effect::SetAside`]).
    aside: Option<Aside>,
    /// The shell answers what it needs before its next input.
    held: Option<Held>,
    folder_look: FolderLook,
    /// The open scan's folder, looked for after a command ([`Effect::LookAfter`]).
    open_look: FolderLook,
    /// The GPU, as the UI reported it (FR-VIEW-05).
    gpu: GpuStatus,
    /// The flat-field files the shell has checked, and those it is checking.
    flats: BTreeMap<PathBuf, FlatState>,
    checking: BTreeSet<PathBuf>,
    /// Work for scans whose flat-field file the shell has yet to report, sent once it has.
    waiting: Work,
    /// The setups as the UI was last told of them.
    last_setups: Vec<SetupView>,
    /// Export destinations the shell checked, and whether each can be written to (FR-EXP-10).
    writable: BTreeMap<PathBuf, bool>,
    /// Those it is checking for the Export tab ([`Effect::CheckWritable`]).
    checking_writable: BTreeSet<PathBuf>,
    /// The file names last asked about in each destination that are there.
    existing: BTreeMap<PathBuf, BTreeSet<String>>,
    exports: crate::jobs::Queue,
    next_rev: u64,
    seq: u64,
    ids: Box<dyn IdSource + Send>,
}

type Result<T> = std::result::Result<T, CommandError>;

struct Rendering {
    source: Source,
    look: VariantLook,
    lab: halid_core::LabConfig,
    frames: Vec<RenderFrame>,
}

fn not_found(what: Thing, id: impl ToString) -> CommandError {
    CommandError::NotFound {
        what,
        id: id.to_string(),
    }
}

/// The scan whose folder a command reads or writes at once; an edit's waits for its save.
fn at_once(command: &Command) -> Option<&ScanId> {
    match command {
        Command::OpenScan { scan, .. }
        | Command::StartOver { scan }
        | Command::BringBack { scan, .. }
        | Command::EarlierSettings { scan }
        | Command::DeleteVariant { scan, .. }
        | Command::PlanExport { scan, .. }
        | Command::Export { scan, .. } => Some(scan),
        Command::Snapshot
        | Command::GetCatalog
        | Command::CheckFlat { .. }
        | Command::ExportKeyMap { .. }
        | Command::ReadKeyMap { .. }
        | Command::ScanCamera
        | Command::ImportScan { .. }
        | Command::RelinkScan { .. }
        | Command::CheckScans
        | Command::KeepMine { .. }
        | Command::TakeTheirs { .. }
        | Command::ScanFolder { .. }
        | Command::FindScans { .. }
        | Command::CloseFindScans
        | Command::AddFoundScans
        | Command::PickNeutral { .. }
        | Command::SampleBase { .. }
        | Command::SetLibraryQuery { .. }
        | Command::SuggestRollName { .. }
        | Command::SuggestNames { .. }
        | Command::UpdateRollMeta { .. }
        | Command::AddCustomStock { .. }
        | Command::SetPreferences { .. }
        | Command::SetPreference { .. }
        | Command::SetKeyMap { .. }
        | Command::CreateSetup { .. }
        | Command::UpdateSetup { .. }
        | Command::SetSetupFlat { .. }
        | Command::DeleteSetup { .. }
        | Command::SetScanSetup { .. }
        | Command::KeepScanSetup { .. }
        | Command::CreateRecipe { .. }
        | Command::UpdateRecipe { .. }
        | Command::DeleteRecipe { .. }
        | Command::SetVariantRecipe { .. }
        | Command::CreateExportPreset { .. }
        | Command::RenameExportPreset { .. }
        | Command::SaveExportPreset { .. }
        | Command::DeleteExportPreset { .. }
        | Command::ChooseExportPreset { .. }
        | Command::RelinkFlat { .. }
        | Command::CreateVariant { .. }
        | Command::GetVariant { .. }
        | Command::SetRollVariant { .. }
        | Command::VariantControl { .. }
        | Command::RenameVariant { .. }
        | Command::SetPick { .. }
        | Command::RemoveFromLibrary { .. }
        | Command::LibraryUndo
        | Command::LibraryRedo
        | Command::CloseFolder
        | Command::ChangeImport { .. }
        | Command::CheckImportFlat
        | Command::CloseScan
        | Command::ApplyAction { .. }
        | Command::CopySettings { .. }
        | Command::Paste { .. }
        | Command::Decide { .. }
        | Command::Sync { .. }
        | Command::ApplyGeometry { .. }
        | Command::FitCrop { .. }
        | Command::FitCorners { .. }
        | Command::DetectAgain { .. }
        | Command::FlipScan { .. }
        | Command::TurnScan { .. }
        | Command::Undo { .. }
        | Command::Redo { .. }
        | Command::SetActiveFrame { .. }
        | Command::NamePreview { .. }
        | Command::CancelJob { .. }
        | Command::CancelAll
        | Command::RetryJob { .. }
        | Command::ClearJobs
        | Command::GpuFixtures
        | Command::ReportGpu { .. } => None,
    }
}

impl Core {
    pub fn new(init: Init, ids: Box<dyn IdSource + Send>) -> Self {
        let mut rolls = init.library.rolls;
        rolls.iter_mut().for_each(RollEntry::order_scans);
        Self {
            rolls,
            docs: HashMap::new(),
            offline: query::Offline::new(),
            unreadable: BTreeMap::new(),
            custom_stocks: init.custom_stocks,
            setups: init.setups,
            located_flats: init.library.located_flats,
            recipes: init.recipes,
            recipe_by_stock: init.recipe_by_stock,
            export_presets: init.export_presets,
            prefs: init.preferences,
            keymap: init.keymap,
            query: LibraryQuery::default(),
            last_view: None,
            roll_variant: None,
            last_roll_variant: None,
            open: None,
            deleted: Deletions::default(),
            clipboard: None,
            paste_groups: PasteGroup::ALL.to_vec(),
            importing: BTreeMap::new(),
            import: ImportSetup::default(),
            last_import: None,
            flat_check: None,
            aside: None,
            held: None,
            folder_look: FolderLook::Idle,
            open_look: FolderLook::Idle,
            find: None,
            last_find: None,
            adding: None,
            elsewhere: Vec::new(),
            looking_saved: None,
            reloading: BTreeSet::new(),
            folder: ImportFolder::default(),
            gpu: GpuStatus::Untested,
            flats: BTreeMap::new(),
            checking: BTreeSet::new(),
            waiting: Work::default(),
            last_setups: Vec::new(),
            writable: BTreeMap::new(),
            checking_writable: BTreeSet::new(),
            existing: BTreeMap::new(),
            exports: crate::jobs::Queue::default(),
            next_rev: 0,
            seq: 0,
            ids,
        }
    }

    /// The folder a command reads or writes at once, unless its scan is offline (FR-LIB-11).
    fn look_for(&self, command: &Command) -> Vec<ScanToLoad> {
        at_once(command)
            .filter(|scan| !self.offline.contains_key(*scan))
            .and_then(|scan| {
                Some(ScanToLoad {
                    scan: scan.clone(),
                    folder: self.folder(scan)?,
                })
            })
            .into_iter()
            .collect()
    }

    /// The open scan's, which a command may have edited; one look at a time ([`FolderLook`]).
    fn look_after(&mut self, tx: &mut Tx) {
        if self.open_look != FolderLook::Idle {
            self.open_look = FolderLook::Again;
            return;
        }
        let Some((scan, folder)) = self
            .open
            .as_ref()
            .map(|(scan, _)| scan)
            .filter(|scan| !self.offline.contains_key(*scan))
            .and_then(|scan| Some((scan.clone(), self.folder(scan)?)))
        else {
            return;
        };
        self.open_look = FolderLook::UnderWay;
        tx.effects.push(Effect::LookAfter { scan, folder });
    }

    fn needs_files(&self, command: &Command) -> Needs {
        // A new stock moves the variants on the old one's film type: all of them, so the reply can count them.
        if let Command::UpdateRollMeta {
            roll,
            patch: RollPatch { stock: Some(_), .. },
        } = command
        {
            let scans = self
                .roll_index(roll)
                .map(|i| self.rolls[i].scans.as_slice())
                .unwrap_or_default()
                .iter()
                .filter(|e| !self.docs.contains_key(&e.id) && !self.offline.contains_key(&e.id))
                .map(|e| ScanToLoad {
                    scan: e.id.clone(),
                    folder: e.path.clone(),
                })
                .collect();
            return Needs { scans };
        }
        let scan = match command {
            Command::OpenScan { scan, .. }
            | Command::CreateVariant { scan, .. }
            | Command::RenameVariant { scan, .. }
            | Command::DeleteVariant { scan, .. }
            | Command::SetScanSetup { scan, .. }
            | Command::KeepScanSetup { scan }
            | Command::SetVariantRecipe { scan, .. }
            | Command::RelinkFlat { scan, .. }
            | Command::GetVariant { scan, .. }
            | Command::SetRollVariant {
                variant: Some(Pick { scan, .. }),
            }
            | Command::VariantControl { scan, .. }
            | Command::PlanExport { scan, .. }
            | Command::Export { scan, .. } => scan,
            _ => return Needs::default(),
        };
        let scans = match self.scan_entry(scan) {
            Some((_, e)) if !self.docs.contains_key(scan) => vec![ScanToLoad {
                scan: scan.clone(),
                folder: e.path.clone(),
            }],
            _ => Vec::new(),
        };
        Needs { scans }
    }

    /// Where a command would export to, and the names a plan would write there.
    fn destination_check(&self, command: &Command) -> Option<(PathBuf, Vec<String>)> {
        let (scan, names) = match (command, &self.open) {
            (
                Command::PlanExport {
                    scan,
                    variant,
                    scope,
                },
                _,
            ) => (scan, self.offer_names(scan, variant, scope)),
            (Command::Export { scan, .. }, _) => (scan, Vec::new()),
            _ => return None,
        };
        if self.offline.contains_key(scan) {
            return None;
        }
        Some((self.export_destination(scan)?, names))
    }

    fn hold(&mut self, command: Command, tx: &mut Tx) -> Result<Reply> {
        let look_for = self.look_for(&command);
        let looking = !look_for.is_empty();
        if looking {
            tx.effects.push(Effect::LookFor { folders: look_for });
        } else {
            self.look_after(tx);
        }
        self.held = Some(Held {
            command,
            looking,
            asked: false,
            reads: BTreeSet::new(),
            checked: false,
            destination: None,
            saving: false,
        });
        self.go_on(tx)
    }

    /// Its reply is the last answer's; until then each answer's is [`Reply::Pending`].
    fn go_on(&mut self, tx: &mut Tx) -> Result<Reply> {
        let Some(mut held) = self.held.take() else {
            return Ok(Reply::Done);
        };
        if !held.looking && !held.asked {
            self.ask_first(&mut held, tx);
        }
        if held.asked && held.reads.is_empty() && !held.checked {
            held.checked = true;
            if let Some((folder, names)) = self.destination_check(&held.command) {
                held.destination = Some(folder.clone());
                tx.effects.push(Effect::CheckDestination { folder, names });
            }
        }
        if held.ready() {
            return self.command(held.command, tx);
        }
        self.held = Some(held);
        Ok(Reply::Pending)
    }

    fn ask_first(&self, held: &mut Held, tx: &mut Tx) {
        held.asked = true;
        let needs = self.needs_files(&held.command);
        for ScanToLoad { scan, folder } in needs.scans {
            tx.effects.push(Effect::ReadScan {
                unreadable: self.unreadable.get(&scan).cloned(),
                scan: scan.clone(),
                folder,
            });
            held.reads.insert(scan);
        }
        // Removed from the library, a scan is forgotten: what it has to save goes first.
        if matches!(held.command, Command::RemoveFromLibrary { apply: true, .. }) {
            tx.effects.push(Effect::SaveAll);
            held.saving = true;
        }
    }

    pub fn handle(&mut self, input: Input) -> Output {
        self.seq += 1;
        let mut tx = Tx::default();
        let outcome = match input {
            Input::Command(c) => self.hold(c, &mut tx),
            Input::Fact(f) => {
                let answer = self.held.as_mut().is_some_and(|h| h.answered(&f));
                let taken = self.fact(f, &mut tx);
                if answer {
                    self.go_on(&mut tx)
                } else {
                    taken
                }
            }
        };
        let outcome = match outcome {
            Ok(reply) => Outcome::Ok(reply),
            Err(e) => Outcome::Error(e),
        };
        self.finish(&mut tx);
        Output {
            response: Response {
                seq: self.seq,
                outcome,
            },
            batch: Batch {
                seq: self.seq,
                events: tx.events,
            },
            effects: tx.effects,
        }
    }

    fn roll_index(&self, roll: &RollId) -> Result<usize> {
        self.rolls
            .iter()
            .position(|r| &r.meta.id == roll)
            .ok_or_else(|| not_found(Thing::Roll, roll))
    }

    fn scan_entry(&self, scan: &ScanId) -> Option<(&RollEntry, &ScanEntry)> {
        self.rolls
            .iter()
            .find_map(|r| r.scans.iter().find(|s| &s.id == scan).map(|s| (r, s)))
    }

    fn entry_mut(&mut self, scan: &ScanId) -> Option<(RollId, &mut ScanEntry)> {
        self.rolls.iter_mut().find_map(|r| {
            let entry = r.scans.iter_mut().find(|s| &s.id == scan)?;
            Some((r.meta.id.clone(), entry))
        })
    }

    fn roll_of(&self, scan: &ScanId) -> Result<RollId> {
        self.scan_entry(scan)
            .map(|(r, _)| r.meta.id.clone())
            .ok_or_else(|| not_found(Thing::Scan, scan))
    }

    fn docs(&self, scan: &ScanId) -> Result<&ScanDocs> {
        self.scan_entry(scan)
            .ok_or_else(|| not_found(Thing::Scan, scan))?;
        self.docs.get(scan).ok_or_else(|| self.not_loaded(scan))
    }

    fn not_loaded(&self, scan: &ScanId) -> CommandError {
        match self.unreadable.get(scan) {
            Some(problem) => CommandError::UnreadableState {
                problem: problem.clone(),
            },
            None => CommandError::NotLoaded { scan: scan.clone() },
        }
    }

    fn is_open(&self, scan: &ScanId, variant: &VariantId) -> bool {
        self.open
            .as_ref()
            .is_some_and(|(s, v)| s == scan && v == variant)
    }

    fn opened(&self) -> Result<(&ScanId, &ScanDocs, &Variant)> {
        let (scan, variant) = self.open.as_ref().ok_or(CommandError::NoOpenScan)?;
        let docs = self.docs.get(scan).ok_or(CommandError::NoOpenScan)?;
        Ok((
            scan,
            docs,
            docs.variant(variant).ok_or(CommandError::NoOpenScan)?,
        ))
    }

    /// Not while the scan is offline (FR-LIB-11).
    fn editing(&self) -> Result<(&ScanId, &ScanDocs, &Variant)> {
        let (scan, docs, v) = self.opened()?;
        self.ensure_online(scan)?;
        Ok((scan, docs, v))
    }

    fn ensure_online(&self, scan: &ScanId) -> Result<()> {
        if self.offline.contains_key(scan) {
            return Err(CommandError::Offline { scan: scan.clone() });
        }
        Ok(())
    }

    fn variant_mut(&mut self, scan: &ScanId, variant: &VariantId) -> Option<&mut Variant> {
        self.docs
            .get_mut(scan)?
            .variants
            .iter_mut()
            .find(|v| &v.meta.id == variant)
    }

    fn command(&mut self, command: Command, tx: &mut Tx) -> Result<Reply> {
        match command {
            Command::Snapshot => {
                self.snapshot(tx);
                Ok(Reply::Done)
            }
            Command::GetVariant { scan, variant } => {
                self.variant_view(&scan, &variant)
                    .map(|variant| Reply::Variant {
                        variant: Box::new(variant),
                    })
            }
            Command::SetRollVariant { variant } => {
                self.roll_variant = variant;
                let view = self.roll_variant_view();
                self.last_roll_variant = view.clone();
                tx.events.push(Event::RollVariant { variant: view });
                Ok(Reply::Done)
            }
            Command::VariantControl {
                scan,
                variant,
                control,
                op,
            } => self.variant_control(&scan, &variant, control, &op, tx),
            Command::CreateSetup { name } => self.create_setup(&name, tx),
            Command::UpdateSetup { setup, patch } => self.update_setup(&setup, patch, tx),
            Command::SetSetupFlat { setup, flat } => self.set_setup_flat(&setup, flat, tx),
            Command::DeleteSetup { setup } => self.delete_setup(&setup, tx),
            Command::SetScanSetup { scan, setup, apply } => {
                self.set_scan_setup(&scan, &setup, apply, tx)
            }
            Command::KeepScanSetup { scan } => self.keep_scan_setup(&scan, tx),
            Command::RelinkFlat { scan, flat } => self.relink_flat(&scan, flat, tx),
            Command::CreateRecipe { name, from } => self.create_recipe(&name, &from, tx),
            Command::UpdateRecipe { recipe, patch } => self.update_recipe(&recipe, patch, tx),
            Command::DeleteRecipe { recipe } => self.delete_recipe(&recipe, tx),
            Command::SetVariantRecipe {
                scan,
                variant,
                recipe,
            } => self.set_variant_recipe(&scan, &variant, recipe.as_deref(), tx),
            Command::CreateExportPreset { name } => self.create_preset(&name, tx),
            Command::RenameExportPreset { preset, name } => self.rename_preset(&preset, &name, tx),
            Command::SaveExportPreset { preset } => self.save_preset(&preset, tx),
            Command::DeleteExportPreset { preset } => self.delete_preset(&preset, tx),
            Command::ChooseExportPreset { preset } => self.choose_preset(preset.as_deref(), tx),
            Command::GpuFixtures => {
                let [c41, bw] = preview::fixtures();
                Ok(Reply::GpuFixtures { c41, bw })
            }
            Command::ReportGpu { report } => {
                self.report_gpu(report, tx);
                Ok(Reply::Done)
            }
            // What needs the shell's I/O asks for it, and replies with the answer.
            Command::CheckFlat { flat, folder } => {
                tx.effects.push(Effect::CheckFlat { flat, folder });
                Ok(Reply::Pending)
            }
            Command::ExportKeyMap { path } => {
                tx.effects.push(Effect::WriteKeyMap {
                    path,
                    overrides: self.keymap.clone(),
                });
                Ok(Reply::Pending)
            }
            Command::ReadKeyMap { path } => {
                tx.effects.push(Effect::ReadKeyMap { path });
                Ok(Reply::Pending)
            }
            Command::ScanCamera => {
                let raw = self
                    .open
                    .as_ref()
                    .and_then(|(scan, _)| Some(self.folder(scan)?.join(self.first_file(scan)?)));
                Ok(match raw {
                    Some(raw) => {
                        tx.effects.push(Effect::ReadCamera { raw });
                        Reply::Pending
                    }
                    None => Reply::ScanCamera { camera: None },
                })
            }
            Command::PickNeutral {
                frame,
                region,
                apply,
            } => {
                let job = Box::new(self.sample_job(&frame)?);
                tx.effects
                    .push(Effect::SampleNeutral { job, region, apply });
                Ok(Reply::Pending)
            }
            Command::SampleBase {
                frame,
                region,
                apply,
            } => {
                let job = Box::new(self.sample_job(&frame)?);
                tx.effects.push(Effect::SampleBase { job, region, apply });
                Ok(Reply::Pending)
            }
            Command::ImportScan {
                path,
                target,
                setup,
                recipe,
                scan_date,
                settings,
                upside_down,
            } => {
                tx.effects.push(Effect::ReadImport {
                    path,
                    target,
                    setup,
                    recipe,
                    scan_date,
                    settings,
                    upside_down,
                });
                Ok(Reply::Pending)
            }
            Command::BringBack { scan, name } => {
                let folder = self.folder(&scan).ok_or_else(|| CommandError::NotFound {
                    what: Thing::EarlierSettings,
                    id: name.clone(),
                })?;
                tx.effects.push(Effect::PeekEarlier { scan, folder, name });
                Ok(Reply::Pending)
            }
            Command::RelinkScan { scan, path } => {
                let others = self
                    .relink_candidates(&scan, &path)
                    .into_iter()
                    .map(|(scan, folder)| ScanToLoad { scan, folder })
                    .collect();
                tx.effects.push(Effect::ReadRelink {
                    scan,
                    chosen: path,
                    others,
                });
                Ok(Reply::Pending)
            }
            Command::CheckScans => {
                self.check_folders(tx);
                self.check_saved(tx);
                Ok(Reply::Done)
            }
            Command::KeepMine { scan } => self.keep_mine(scan, tx),
            Command::TakeTheirs { scan } => self.take_theirs(scan, tx),
            Command::ScanFolder { path } => {
                tx.effects.push(Effect::ListFolder { path });
                Ok(Reply::Pending)
            }
            Command::FindScans { path } => {
                self.find_scans(path, tx);
                Ok(Reply::Done)
            }
            Command::CloseFindScans => {
                self.close_find_scans(tx);
                Ok(Reply::Done)
            }
            Command::AddFoundScans => self.add_found_scans(tx),
            // A scan without a folder is refused as one that can't start over.
            Command::StartOver { scan } => match self.folder(&scan) {
                Some(folder) => {
                    tx.effects.push(Effect::StartOver { scan, folder });
                    Ok(Reply::Pending)
                }
                None => self.start_over(scan, Vec::new(), tx),
            },
            Command::EarlierSettings { scan } => {
                let folder = self
                    .folder(&scan)
                    .ok_or_else(|| not_found(Thing::Scan, &scan))?;
                tx.effects.push(Effect::ReadEarlier { folder });
                Ok(Reply::Pending)
            }
            Command::GetCatalog => Ok(Reply::Catalog {
                formats: halid_core::model::Format::NAMED
                    .into_iter()
                    .map(FormatInfo::of)
                    .collect(),
                stocks: halid_core::model::stock::catalog().to_vec(),
                raw_extensions: halid_core::model::RAW_EXTENSIONS
                    .iter()
                    .map(|e| e.to_string())
                    .collect(),
                controls: Control::ALL.map(Control::spec).to_vec(),
                tokens: Token::ALL.map(Token::spec).to_vec(),
            }),
            Command::PlanExport {
                scan,
                variant,
                scope,
            } => self
                .plan_export(&scan, &variant, &scope)
                .map(|plan| Reply::ExportPlan {
                    plan: Box::new(plan),
                }),
            Command::Export {
                scan,
                variant,
                offer,
            } => self.export(&scan, &variant, offer, tx),
            Command::CancelJob { job } => {
                let next = self
                    .exports
                    .cancel(job)
                    .ok_or_else(|| not_found(Thing::Job, job))?;
                self.queue_changed(next, tx);
                Ok(Reply::Done)
            }
            Command::CancelAll => {
                let next = self.exports.cancel_all();
                self.queue_changed(next, tx);
                Ok(Reply::Done)
            }
            Command::RetryJob { job } => {
                let (job, next) = self
                    .exports
                    .retry(job)
                    .ok_or(CommandError::NothingToExport)?;
                self.queue_changed(next, tx);
                Ok(Reply::ExportStarted { job })
            }
            Command::ClearJobs => {
                self.exports.clear();
                self.queue_changed(Default::default(), tx);
                Ok(Reply::Done)
            }
            Command::NamePreview { frame } => {
                let (scan, _, v) = self.opened()?;
                let preview = self
                    .name_preview(scan, &v.meta.id, &frame)
                    .ok_or_else(|| not_found(Thing::Frame, &frame))?;
                let scan = scan.clone();
                self.check_writable(&scan, tx);
                Ok(Reply::NamePreview { preview })
            }
            Command::SetLibraryQuery { query } => {
                self.query = query;
                tx.view = true;
                Ok(Reply::Done)
            }
            Command::SuggestRollName { stock, shot } => {
                let (name, seq) = names::suggest(stock.as_ref(), &shot, &self.rolls);
                Ok(Reply::RollName {
                    bare: name == names::UNNAMED,
                    name,
                    seq,
                })
            }
            Command::SuggestNames { field, typed, roll } => Ok(Reply::Suggestions {
                names: suggest::suggest(&self.rolls, roll.as_ref(), &field, &typed),
            }),
            Command::UpdateRollMeta { roll, patch } => self.update_roll_meta(&roll, patch, tx),
            Command::AddCustomStock { name, process, iso } => {
                self.add_custom_stock(&name, process, iso, tx)
            }
            Command::SetPreferences { preferences } => {
                self.set_preferences(preferences, tx);
                Ok(Reply::Done)
            }
            Command::SetKeyMap { overrides } => {
                self.set_keymap(overrides, tx);
                Ok(Reply::Done)
            }
            Command::SetPreference { control, op } => {
                let preferences = controls::apply(control, &op, &self.prefs, &())?;
                self.set_preferences(preferences, tx);
                Ok(Reply::Done)
            }
            Command::CreateVariant { scan, from, name } => {
                self.create_variant(&scan, from, name, tx)
            }
            Command::RenameVariant {
                scan,
                variant,
                name,
            } => self.rename_variant(&scan, &variant, &name, tx),
            Command::DeleteVariant {
                scan,
                variant,
                apply,
            } => self.delete_variant(&scan, &variant, apply, tx),
            Command::SetPick { roll, pick } => self.set_pick(&roll, pick, tx),
            Command::RemoveFromLibrary { target, apply } => self.remove(target, apply, tx),
            Command::LibraryUndo => self.library_undo(tx),
            Command::LibraryRedo => self.library_redo(tx),
            Command::CloseFolder => {
                self.close_folder(tx);
                Ok(Reply::Done)
            }
            Command::ChangeImport { patch } => {
                self.change_import(patch, tx);
                Ok(Reply::Done)
            }
            Command::CheckImportFlat => {
                self.check_import_flat(tx);
                Ok(Reply::Done)
            }
            Command::OpenScan { scan, variant } => self.open_variant(scan, variant, tx),
            Command::CloseScan => {
                if self.open.take().is_some() {
                    tx.events.push(Event::ScanClosed);
                }
                // Everything is saved when a scan closes (FR-DATA-03).
                tx.effects.push(Effect::SaveAll);
                Ok(Reply::Done)
            }
            Command::ApplyAction {
                frame,
                action,
                moves_to,
            } => self.apply_action(&frame, action, moves_to, tx),
            Command::DetectAgain { frames } => self.detect_again(&frames, tx),
            Command::FlipScan { frame } => self.flip_scan(&frame, tx),
            Command::TurnScan { frame } => self.turn_scan(&frame, tx),
            Command::FitCrop {
                frame,
                crop,
                hold,
                drawn_in,
            } => self.fit_crop(&frame, crop, hold, drawn_in),
            Command::FitCorners {
                frame,
                corners,
                hold,
                how,
            } => self.fit_corners(&frame, corners, hold, how),
            Command::CopySettings { frame } => self.copy_settings(frame, tx),
            Command::Paste { frames, groups } => self.paste(&frames, groups, tx),
            Command::Decide {
                frames,
                decision,
                moves_to,
            } => self.decide(&frames, decision, moves_to, tx),
            Command::Sync {
                from,
                frames,
                groups,
            } => self.sync(&from, &frames, groups, tx),
            Command::ApplyGeometry { from, frames } => self.apply_geometry(&from, &frames, tx),
            Command::Undo { frame, only } => self.undo(&frame, true, only, tx),
            Command::Redo { frame, only } => self.undo(&frame, false, only, tx),
            Command::SetActiveFrame { frame } => self.set_active_frame(&frame, tx),
        }
    }

    fn fact(&mut self, fact: Fact, tx: &mut Tx) -> Result<Reply> {
        match fact {
            Fact::Started => {
                tx.effects.push(Effect::KeepThumbs {
                    scans: self.scans().into_iter().map(|(scan, _)| scan).collect(),
                });
                self.check_folders(tx);
                Ok(Reply::Done)
            }
            Fact::ScanLoaded {
                scan,
                file,
                variants,
                files,
                kept_at,
                stamps,
            } => {
                self.scan_entry(&scan)
                    .ok_or_else(|| not_found(Thing::Scan, &scan))?;
                let reloading = self.reloading.remove(&scan);
                // Another scan's state: nothing of it is taken or written over (FR-LIB-11).
                if !self.is_its_folder(&scan, Some(&file.scan.id), Some(&files)) {
                    self.set_offline(&scan, None, tx);
                    return Ok(Reply::Done);
                }
                self.load(&scan, *file, variants, stamps, tx);
                self.kept_in(scan.clone(), kept_at, tx);
                self.take_files(&scan, &files, tx);
                self.find_flats(tx);
                if reloading {
                    self.reloaded(&scan, tx);
                }
                Ok(Reply::Done)
            }
            Fact::LookedFor { gone } => {
                for GoneScan { scan, gone } in gone {
                    if self.scan_entry(&scan).is_some() {
                        self.set_offline(&scan, Some(gone), tx);
                    }
                }
                Ok(Reply::Done)
            }
            Fact::LookedAfter { scan, folder, gone } => {
                let again = std::mem::take(&mut self.open_look) == FolderLook::Again;
                // Relinked or removed meanwhile, the scan isn't at that folder any more.
                if let Some(gone) = gone.filter(|_| self.folder(&scan) == Some(folder)) {
                    self.set_offline(&scan, Some(gone), tx);
                }
                if again {
                    self.look_after(tx);
                }
                Ok(Reply::Done)
            }
            // A held command may have waited for it.
            Fact::SavedAll => Ok(Reply::Done),
            Fact::KeptAt { scan, at } => {
                self.kept_in(scan, at, tx);
                Ok(Reply::Done)
            }
            Fact::Saved {
                doc,
                stamp,
                kept_at,
            } => {
                self.saved(doc, stamp, kept_at, tx);
                Ok(Reply::Done)
            }
            Fact::ChangedElsewhere { doc, stamp } => {
                self.changed_elsewhere(doc, stamp, tx);
                Ok(Reply::Done)
            }
            Fact::SavedChecked { scan, rev, stamps } => {
                self.saved_checked(scan, rev, stamps, tx);
                Ok(Reply::Done)
            }
            Fact::DestinationChecked {
                folder,
                writable,
                existing,
            } => {
                self.checking_writable.remove(&folder);
                if self.writable.insert(folder.clone(), writable) != Some(writable) {
                    tx.events.push(Event::Destination {
                        folder: folder.clone(),
                        writable,
                    });
                }
                self.existing.insert(folder, existing.into_iter().collect());
                Ok(Reply::Done)
            }
            Fact::ExportFrameStarted { job, frame } => {
                if self.exports.started(job, &frame) {
                    self.queue_changed(Default::default(), tx);
                }
                Ok(Reply::Done)
            }
            Fact::ExportFrameEnded {
                job,
                frame,
                outcome,
            } => {
                if let Some(next) = self.exports.ended(job, &frame, outcome) {
                    self.queue_changed(next, tx);
                }
                Ok(Reply::Done)
            }
            Fact::Relink {
                scan,
                chosen,
                others,
            } => {
                let relinked = self.relink(&scan, *chosen, others, tx);
                self.find_flats(tx);
                self.save_again(tx);
                relinked
            }
            Fact::ScanUnavailable { scan, gone } => {
                self.reloading.remove(&scan);
                self.scan_entry(&scan)
                    .ok_or_else(|| not_found(Thing::Scan, &scan))?;
                self.set_offline(&scan, gone, tx);
                Ok(Reply::Done)
            }
            Fact::FoldersChecked { folders } => {
                let again = std::mem::take(&mut self.folder_look) == FolderLook::Again;
                for check in folders {
                    self.folder_checked(check, tx);
                }
                self.find_flats(tx);
                // Their flat-field files too: one gone is left out of renders, not failing them.
                tx.effects.push(Effect::CheckFlats {
                    flats: self.flats_in_use(),
                });
                self.save_again(tx);
                if again {
                    self.check_folders(tx);
                }
                Ok(Reply::Done)
            }
            Fact::FlatsFound { flats } => {
                for FlatFound { scan, at } in flats {
                    // A scan gone, or without a setup, since it was asked about: nothing to point.
                    let _ = self.relink_flat(&scan, at, tx);
                }
                Ok(Reply::Done)
            }
            Fact::ScanUnreadable { scan, problem } => {
                self.reloading.remove(&scan);
                self.scan_unreadable(scan, problem, tx)
            }
            Fact::StartingOver { scan, files } => self.start_over(scan, files, tx),
            Fact::FlatChecked { check } => match check {
                FlatReport::Checked {
                    warnings,
                    peak,
                    camera,
                } => Ok(Reply::FlatChecked {
                    warnings,
                    peak,
                    camera,
                }),
                FlatReport::Refused { error } => Err(error),
            },
            Fact::KeyMapWritten { path, problem } => match problem {
                None => Ok(Reply::Done),
                Some(problem) => Err(CommandError::NotWritten {
                    file: path,
                    problem,
                }),
            },
            Fact::KeyMapRead { overrides, problem } => match problem {
                None => Ok(Reply::KeyMap { overrides }),
                Some(problem) => Err(CommandError::UnreadableState { problem }),
            },
            Fact::CameraRead { camera } => Ok(Reply::ScanCamera { camera }),
            Fact::SampleFailed {
                scan,
                file,
                problem,
            } => Err(match problem {
                SampleProblem::NotAnalysed => CommandError::NotAnalysed { scan },
                SampleProblem::Unreadable { problem } => CommandError::Unreadable { file, problem },
                SampleProblem::EmptyRegion => CommandError::EmptyRegion,
            }),
            Fact::EarlierRead { earlier } => Ok(Reply::EarlierSettings { earlier }),
            Fact::SetAside { folder, problem } => {
                let done = self.set_aside(folder, problem, tx);
                if matches!(done, Ok(Reply::Imported { .. })) {
                    self.find_flats(tx);
                }
                done
            }
            Fact::EarlierPeeked {
                scan,
                name,
                settings,
                files,
            } => {
                let settings = settings.ok_or_else(|| CommandError::NotFound {
                    what: Thing::EarlierSettings,
                    id: name.clone(),
                })?;
                let folder = self.bringing_back(&scan, &settings, &files)?;
                tx.effects.push(Effect::BringBack { scan, folder, name });
                Ok(Reply::Pending)
            }
            Fact::BroughtBack {
                scan,
                name,
                path,
                files,
                state,
                set_aside,
                kept_at,
                restored,
            } => {
                let back = match state {
                    FolderState::Saved { scan: state } => {
                        let brought = *state;
                        let id = brought.file.scan.id.clone();
                        let back = self.brought_back(
                            scan,
                            path.clone(),
                            &files,
                            brought,
                            set_aside.clone(),
                            tx,
                        );
                        if back.is_ok() && kept_at.is_some() {
                            self.kept_in(id, kept_at, tx);
                        }
                        back
                    }
                    FolderState::Unreadable { problem } => {
                        Err(CommandError::UnreadableState { problem })
                    }
                    FolderState::Fresh => Err(CommandError::NotFound {
                        what: Thing::EarlierSettings,
                        id: name.clone(),
                    }),
                };
                match back {
                    Ok(reply) => {
                        if !restored.is_empty() {
                            tx.events.push(Event::Restored { files: restored });
                        }
                        Ok(reply)
                    }
                    // They change places again: the scan's own settings back, the earlier aside.
                    Err(e) => {
                        tx.effects.push(Effect::SwapBack {
                            folder: path,
                            own: set_aside,
                            name,
                        });
                        Err(e)
                    }
                }
            }
            Fact::NotBroughtBack { folder, problem } => Err(CommandError::NotWritten {
                file: folder,
                problem,
            }),
            Fact::Restored { files } => {
                tx.events.push(Event::Restored { files });
                Ok(Reply::Done)
            }
            Fact::FolderFound {
                path,
                files,
                settings,
                beside,
            } => self.folder_found(path, files, settings, beside, tx),
            Fact::FolderProgress { rev, read } => {
                self.folder_progress(rev, read, tx);
                Ok(Reply::Done)
            }
            Fact::FolderRead { rev, files } => {
                self.folder_read(rev, files, tx);
                Ok(Reply::Done)
            }
            Fact::FindProgress { rev, looked, found } => {
                self.find_progress(rev, looked, found, tx);
                Ok(Reply::Done)
            }
            Fact::ScansFound { rev, looked, found } => {
                self.scans_found(rev, looked, found, tx);
                Ok(Reply::Done)
            }
            Fact::FoundRead {
                rev,
                folders,
                restored,
            } => {
                self.found_read(rev, folders, restored, tx);
                Ok(Reply::Done)
            }
            Fact::Import(f) => {
                let imported = self.import(*f, tx);
                if matches!(imported, Ok(Reply::Imported { .. })) {
                    self.find_flats(tx);
                }
                imported
            }
            Fact::ImportFlatChecked { rev, check } => {
                self.import_flat_checked(rev, check, tx);
                Ok(Reply::Done)
            }
            Fact::FlatsChecked { flats } => {
                self.flats_checked(flats, tx);
                Ok(Reply::Done)
            }
            Fact::SaveFailed { doc, problem } => {
                tx.events.push(Event::SaveFailed { doc, problem });
                Ok(Reply::Done)
            }
            Fact::VariantNotDeleted {
                scan,
                variant,
                problem,
            } => Ok(self.variant_not_deleted(scan, variant, problem, tx)),
            Fact::Analysed {
                scan,
                variant,
                rev,
                base,
                exposure,
                roll,
                neutral_axis,
                stock_axis,
                blanks,
            } => Ok(self.analysed(
                &scan,
                &variant,
                rev,
                base,
                exposure,
                roll,
                neutral_axis,
                stock_axis,
                blanks,
                tx,
            )),
            Fact::FrameRead {
                scan,
                frame,
                problem,
            } => {
                self.frame_read(&scan, frame, problem, tx);
                Ok(Reply::Done)
            }
            Fact::RenderFailed {
                scan,
                variant,
                frame,
                rev,
                problem,
            } => {
                self.render_failed(&scan, &variant, frame, rev, problem, tx);
                Ok(Reply::Done)
            }
            Fact::AnalysisFailed {
                scan,
                variant,
                rev,
                problem,
            } => {
                self.analysis_failed(&scan, &variant, rev, problem, tx);
                Ok(Reply::Done)
            }
            Fact::FrameDetected {
                scan,
                variant,
                rev,
                frame,
                corners,
                edges,
                base_clips,
            } => {
                self.detected(scan, &variant, rev, frame, corners, edges, base_clips, tx);
                Ok(Reply::Done)
            }
            Fact::NeutralSampled {
                scan,
                variant,
                frame,
                n,
                apply,
            } => self.neutral_sampled(&scan, &variant, frame, n, apply, tx),
            Fact::BaseSampled {
                scan,
                variant,
                frame,
                on,
                base,
                apply: true,
            } => self.base_sampled(&scan, &variant, &frame, on, base, tx),
            // Nothing changes: the reply says what the region lies on.
            Fact::BaseSampled { on, base, .. } => Ok(Reply::BaseProbed { on, base }),
            Fact::Rendered {
                scan,
                variant,
                frame,
                rev,
                stats,
                capture,
            } => {
                self.rendered(&scan, &variant, frame, rev, stats, capture, tx);
                Ok(Reply::Done)
            }
        }
    }

    /// Turn what the input changed into events and effects.
    fn finish(&mut self, tx: &mut Tx) {
        // A new roll's format starts from the last roll's (FR-LIB-06).
        let rolls_changed = !tx.rolls.is_empty() || !tx.removed.is_empty();
        let changed: Vec<RollEntry> = self
            .rolls
            .iter_mut()
            .filter(|r| tx.rolls.contains(&r.meta.id))
            .map(|r| {
                r.order_scans();
                r.clone()
            })
            .collect();
        if !changed.is_empty() {
            tx.events.push(Event::RollsChanged { rolls: changed });
            tx.view = true;
        }
        if !tx.removed.is_empty() {
            tx.events.push(Event::RollsRemoved {
                rolls: std::mem::take(&mut tx.removed),
            });
            tx.view = true;
        }
        if self.roll_variant.is_some() {
            let view = self.roll_variant_view();
            if view != self.last_roll_variant {
                self.last_roll_variant = view.clone();
                tx.events.push(Event::RollVariant { variant: view });
            }
        }
        if tx.view {
            let view = query::view(&self.rolls, &self.offline, &self.query);
            if self.last_view.as_ref() != Some(&view) {
                tx.events.push(Event::LibraryView { view: view.clone() });
                self.last_view = Some(view);
            }
        }
        for doc in &tx.dirty {
            if self.has_document(doc) {
                tx.effects.push(Effect::Write { doc: doc.clone() });
            }
        }
        self.drop_stale_check(&tx.dirty);
        // Work waits for word of its flat-field file, so none starts on one that's gone (§9.6).
        let mut work = std::mem::take(&mut self.waiting);
        let asked = std::mem::take(&mut tx.work);
        // Frames' files don't wait: their embedded previews need no flat-field (FR-IMP-03).
        for scan in asked
            .scans()
            .into_iter()
            .filter(|scan| self.awaits_flat(scan))
        {
            tx.effects.extend(self.frame_files_effect(scan));
        }
        work.add(asked);
        let (ready, waiting) = work.split(|scan| !self.awaits_flat(scan));
        self.waiting = waiting;
        for (scan, variant) in ready.analyses {
            tx.effects.extend(self.analyse_effect(&scan, &variant));
        }
        for ((scan, variant), frames) in ready.renders {
            tx.effects
                .extend(self.render_effect(&scan, &variant, &frames));
        }
        // The import being set up, when it, the setups it's made from or the rolls changed.
        if tx.import || rolls_changed || tx.dirty.contains(&DocRef::Setups) {
            let view = self.import_view();
            if self.last_import.as_ref() != Some(&view) {
                self.last_import = Some(view.clone());
                tx.events.push(Event::Import { import: view });
            }
        }
        // The setups, and how much they're used, as the library now has them.
        if tx.dirty.contains(&DocRef::Setups) || !tx.rolls.is_empty() {
            let views = self.setup_views();
            if views != self.last_setups {
                self.last_setups = views.clone();
                tx.events.push(Event::Setups { setups: views });
            }
        }
        if tx.dirty.contains(&DocRef::Recipes) {
            tx.events.push(self.recipes_event());
        }
        if tx.presets {
            tx.events.push(self.presets_event());
        }
        if tx.find
            || (self.find_shown()
                && (rolls_changed
                    || tx
                        .events
                        .iter()
                        .any(|e| matches!(e, Event::ScanStatus { .. }))))
        {
            let find = self.find_view();
            if find != self.last_find {
                self.last_find = find.clone();
                tx.events.push(Event::FindScans { find });
            }
        }
        self.check_new_flats(tx);
    }

    /// What the shell writes for an [`Effect::Write`]; `None` once it's gone.
    pub fn document(&self, doc: &DocRef) -> Option<Doc> {
        Some(match doc {
            DocRef::Library => Doc::Library {
                file: LibraryFile {
                    located_flats: self.located_flats.clone(),
                    ..LibraryFile::new(self.rolls.clone())
                },
            },
            DocRef::CustomStocks => Doc::CustomStocks {
                file: StocksFile {
                    schema_version: CONFIG_SCHEMA_VERSION,
                    stocks: self.custom_stocks.clone(),
                },
            },
            DocRef::Setups => Doc::Setups {
                file: SetupsFile {
                    schema_version: CONFIG_SCHEMA_VERSION,
                    setups: self.setups.clone(),
                },
            },
            DocRef::ExportPresets => Doc::ExportPresets {
                file: ExportPresetsFile {
                    schema_version: CONFIG_SCHEMA_VERSION,
                    presets: self.export_presets.clone(),
                },
            },
            DocRef::Recipes => Doc::Recipes {
                file: RecipesFile {
                    schema_version: CONFIG_SCHEMA_VERSION,
                    recipes: self.recipes.clone(),
                    by_stock: self.recipe_by_stock.clone(),
                },
            },
            DocRef::Preferences => Doc::Preferences {
                file: PreferencesFile {
                    schema_version: PREFERENCES_SCHEMA_VERSION,
                    preferences: self.prefs.clone(),
                },
            },
            DocRef::KeyMap => Doc::KeyMap {
                file: KeyMapFile {
                    schema_version: KEYMAP_SCHEMA_VERSION,
                    overrides: self.keymap.clone(),
                },
            },
            DocRef::Scan { scan } => {
                let docs = self.docs.get(scan)?;
                Doc::Scan {
                    folder: self.folder(scan)?,
                    file: Box::new(docs.file.clone()),
                    base: docs.stamps.scan.clone(),
                }
            }
            DocRef::Variant { scan, variant } => {
                let docs = self.docs.get(scan)?;
                Doc::Variant {
                    folder: self.folder(scan)?,
                    scan: scan.clone(),
                    frames: docs.file.scan.frames.clone(),
                    variant: Box::new(docs.variant(variant)?.clone()),
                    base: docs.stamps.variants.get(variant).cloned(),
                }
            }
        })
    }

    /// Whether there's a document to save, without making its content.
    fn has_document(&self, doc: &DocRef) -> bool {
        match doc {
            DocRef::Library
            | DocRef::CustomStocks
            | DocRef::Setups
            | DocRef::Recipes
            | DocRef::ExportPresets
            | DocRef::Preferences
            | DocRef::KeyMap => true,
            DocRef::Scan { scan } => self.folder(scan).is_some() && self.docs.contains_key(scan),
            DocRef::Variant { scan, variant } => {
                self.folder(scan).is_some()
                    && self
                        .docs
                        .get(scan)
                        .is_some_and(|d| d.variants.iter().any(|v| &v.meta.id == variant))
            }
        }
    }
}
