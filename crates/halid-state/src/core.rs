//! The core: all of the app's state, and the one function that changes it.
//!
//! [`Core::handle`] takes an [`Input`] and returns an [`Output`]: the
//! response, the batch of events for the UI, and the effects for the shell.
//! It does no I/O. Commands validate before they change anything, so a
//! refused command leaves the state as it was.
//!
//! The rules are split by area: the library, the variants, the open scan
//! (`edit`), analysis and rendering, import, offline scans and "Locate…"
//! (`relink`), the scan setups, the recipes, export and its presets, and
//! what the shell reads of the state between inputs (`queries`). This
//! module keeps the state, the lookups, the routing of each input, and
//! what its changes become.

mod analysis;
mod edit;
mod export;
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
    /// The edges each frame's latest detection found on its capture, which
    /// corners moved by hand are fitted to (FR-GEO-09).
    edges: HashMap<FrameId, Edges>,
    /// Frames whose RAW file couldn't be read, as the last analysis found
    /// (NFR-REL-03).
    unread: HashMap<FrameId, FileProblem>,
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
    /// Frames whose last render failed, until one succeeds (NFR-REL-03).
    failed: HashMap<FrameId, FileProblem>,
    /// Why the last analysis found no base and levels, if it didn't.
    analysis: Option<AnalysisProblem>,
    /// The revision of the analysis last asked for: what an older one
    /// reports is superseded.
    analysis_rev: u64,
    /// A frame that began teaching its run of the roll, or was placed again
    /// while it does (FR-GEO-11), until the analysis that follows is done.
    lesson: Option<Lesson>,
}

/// What a frame placed by hand taught its run, as the analysis comes in:
/// the frame's number, and the frames to check placed again by it.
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
            edges: HashMap::new(),
            unread: HashMap::new(),
            sessions: HashMap::new(),
        }
    }

    /// A variant's session; `None` for a variant the scan doesn't have, so
    /// a late report about a deleted one leaves nothing behind.
    fn session(&mut self, variant: &VariantId) -> Option<&mut Session> {
        self.variants
            .iter()
            .any(|v| &v.meta.id == variant)
            .then(|| self.sessions.entry(variant.clone()).or_default())
    }

    fn stats(&self, variant: &VariantId, frame: &FrameId) -> Option<&RenderStats> {
        self.sessions.get(variant)?.stats.get(frame)
    }

    /// Why a frame shows no picture in a variant: its RAW file unread, or
    /// its render failed.
    fn problem(&self, variant: &VariantId, frame: &FrameId) -> Option<FrameProblem> {
        if let Some(&problem) = self.unread.get(frame) {
            return Some(FrameProblem::Unreadable { problem });
        }
        let problem = *self.sessions.get(variant)?.failed.get(frame)?;
        Some(FrameProblem::NotRendered { problem })
    }

    fn analysis(&self, variant: &VariantId) -> Option<AnalysisProblem> {
        self.sessions.get(variant)?.analysis
    }

    fn variant(&self, id: &VariantId) -> Option<&Variant> {
        self.variants.iter().find(|v| &v.meta.id == id)
    }

    /// The flat-field file of its own copy of its setup.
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

    /// What a frame's settings read and change by in one of the scan's
    /// variants: its film, the levels of the frame's last render, and the
    /// scan's optics.
    fn rules(&self, v: &Variant, frame: &FrameId) -> controls::Context {
        controls::Context {
            film: v.meta.film_type,
            rendered_levels: self.stats(&v.meta.id, frame).and_then(|s| s.levels),
            optics: self.file.scan.optics(self.file.roll.format),
        }
    }

    /// Each of the scan's frames with a variant's settings of it, in frame
    /// order. A variant is conformed to its scan's frames when it is loaded
    /// or made, so it has settings for every one.
    fn edits<'a>(&'a self, v: &'a Variant) -> impl Iterator<Item = (&'a ScanFrame, &'a FrameEdit)> {
        self.file
            .scan
            .frames
            .iter()
            .map(move |f| (f, v.frame(&f.id).expect("conformed")))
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

/// The deletes the roll page can undo, and those it can redo.
#[derive(Clone, Debug, Default)]
struct Deletions {
    undo: Vec<Deleted>,
    redo: Vec<Deleted>,
}

/// The folder an import is choosing (FR-IMP-01): the one being read, the
/// latest asked for, and the one last summed up, shown until another is.
#[derive(Default)]
struct ImportFolder {
    reading: Option<FolderRead>,
    listing: Option<FolderListing>,
}

/// A folder being read to import ([`Effect::ReadFolder`]), and what the
/// shell found of it before: what its listing is summed up with.
struct FolderRead {
    rev: u64,
    view: FolderReading,
    settings: Option<FolderSettings>,
    beside: Vec<Neighbour>,
}

/// What starts over once a folder's state is set aside: an import, or a
/// library scan made anew.
enum Aside {
    Import(Box<FolderImport>),
    StartOver { scan: ScanId, files: Vec<RawFile> },
}

/// A command held until the shell has answered what it needs first.
struct Held {
    command: Command,
    /// Its folders are being looked for ([`Effect::LookFor`]): what it
    /// needs next is asked for once they are, as it depends on which are
    /// there.
    looking: bool,
    /// What it needs next has been asked for.
    asked: bool,
    /// The scans being read for it.
    reads: BTreeSet<ScanId>,
    /// Its export destination, being checked.
    destination: Option<PathBuf>,
    /// What was still to save, being saved.
    saving: bool,
}

impl Held {
    fn ready(&self) -> bool {
        self.asked
            && !self.looking
            && self.reads.is_empty()
            && self.destination.is_none()
            && !self.saving
    }

    /// Takes what `fact` answers off what the command waits for: whether
    /// it answered any of it.
    fn answered(&mut self, fact: &Fact) -> bool {
        match fact {
            Fact::LookedFor { .. } => std::mem::take(&mut self.looking),
            Fact::ScanLoaded { scan, .. }
            | Fact::ScanUnavailable { scan }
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

/// What a command needs read or checked before it runs, once its folders
/// are looked for.
#[derive(Default)]
struct Needs {
    scans: Vec<ScanToLoad>,
    writable: Option<PathBuf>,
}

/// Whether the scans' folders are being looked for (FR-LIB-11): one look at
/// a time, as on a share that doesn't answer each waits for its timeout,
/// and, asked for meanwhile, one more after it, as a drive may have come or
/// gone since it started.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum FolderLook {
    #[default]
    Idle,
    UnderWay,
    Again,
}

/// The import's flat-field, asked to be checked against its folder.
struct FlatAsked {
    flat: PathBuf,
    folder: PathBuf,
    rev: u64,
    check: Option<FlatReport>,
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

/// What an import's progress counts its frames through (FR-IMP-04).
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
    /// The documents to save; the setups and the recipes among them are
    /// sent to the UI too.
    dirty: BTreeSet<DocRef>,
    rolls: BTreeSet<RollId>,
    removed: Vec<RollId>,
    view: bool,
    /// The import being set up may have changed: its scan setup, or its folder.
    import: bool,
    work: Work,
    /// The export presets changed, or the settings in use.
    presets: bool,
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
        self.work
            .renders
            .entry((scan.clone(), variant.clone()))
            .or_default()
            .extend(frames);
    }
}

/// Variants to analyse, and frames to render, with the settings they have
/// when they're sent.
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

    /// The scans it's for.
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

/// How a change to frames goes into their history.
enum Record {
    /// It doesn't: an undo or redo.
    Not,
    /// A change of its own, made from this frame, with its settings before.
    From((FrameId, FrameEdit)),
    /// A step of a run, made from this frame: amending the change the run made.
    Run(RunId, (FrameId, FrameEdit)),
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
    /// Flat-field files "Locate…" found elsewhere: the library's
    /// `locatedFlats`.
    located_flats: BTreeMap<String, String>,
    recipes: Vec<Recipe>,
    recipe_by_stock: BTreeMap<String, String>,
    export_presets: Vec<ExportPreset>,
    prefs: Preferences,
    keymap: Vec<KeyOverride>,
    query: LibraryQuery,
    last_view: Option<LibraryView>,
    open: Option<(ScanId, VariantId)>,
    deleted: Deletions,
    /// The frame "Copy" kept, its number, and its settings then, with how
    /// its controls read them (FR-ROLL-01); and the groups the last paste
    /// chose (FR-ROLL-02).
    clipboard: Option<(FrameId, u32, FrameEdit, controls::Values)>,
    paste_groups: Vec<PasteGroup>,
    importing: BTreeMap<ScanId, Importing>,
    folder: ImportFolder,
    /// The scan setup of the import being set up, as chosen (FR-IMP-06),
    /// and what its steps were last told of it.
    import: ImportSetup,
    last_import: Option<ImportView>,
    /// The import's flat-field as last asked to be checked against its
    /// folder, at a revision, and the shell's answer once it's in.
    flat_check: Option<FlatAsked>,
    /// What waits for a folder's state to be set aside ([`Effect::SetAside`]).
    aside: Option<Aside>,
    /// The command waiting for what it needs first: the shell answers
    /// before its next input.
    held: Option<Held>,
    folder_look: FolderLook,
    /// The GPU, as the UI reported it (FR-VIEW-05).
    gpu: GpuStatus,
    /// The flat-field files the shell has checked, and those it is checking.
    flats: BTreeMap<PathBuf, FlatState>,
    checking: BTreeSet<PathBuf>,
    /// The analyses and renders of scans whose flat-field file the shell
    /// has yet to say is there or not, sent once it has.
    waiting: Work,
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

/// What renders frames of a variant (§9.4): its source and look, what a
/// Lab step is worth, and each frame at its revision, in frame order.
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

impl Core {
    pub fn new(init: Init, ids: Box<dyn IdSource + Send>) -> Self {
        Self {
            rolls: init.library.rolls,
            docs: HashMap::new(),
            offline: BTreeSet::new(),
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
            folder: ImportFolder::default(),
            gpu: GpuStatus::Untested,
            flats: BTreeMap::new(),
            checking: BTreeSet::new(),
            waiting: Work::default(),
            last_setups: Vec::new(),
            writable: BTreeMap::new(),
            exports: crate::jobs::Queue::default(),
            next_rev: 0,
            seq: 0,
            ids,
        }
    }

    /// The folders to look for before a command (FR-LIB-11): the scan it
    /// opens, and the one open, which it may edit, unless offline.
    fn look_for(&self, command: &Command) -> Vec<ScanToLoad> {
        let opening = match command {
            Command::OpenScan { scan, .. } => Some(scan),
            _ => None,
        };
        opening
            .into_iter()
            .chain(self.open.as_ref().map(|(scan, _)| scan))
            .filter(|scan| !self.offline.contains(*scan))
            .filter_map(|scan| {
                Some(ScanToLoad {
                    scan: scan.clone(),
                    folder: self.folder(scan)?,
                })
            })
            .collect()
    }

    /// What a command needs read or checked before it runs.
    fn needs_files(&self, command: &Command) -> Needs {
        // The Export tab's preview: where the open scan's files would go.
        if let (Command::NamePreview { .. }, Some((scan, _))) = (command, &self.open) {
            let writable = if self.offline.contains(scan) {
                None
            } else {
                self.export_destination(scan)
            };
            return Needs {
                writable,
                ..Needs::default()
            };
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
        let writable = match command {
            Command::PlanExport { .. } | Command::Export { .. } if !self.offline.contains(scan) => {
                self.export_destination(scan)
            }
            _ => None,
        };
        Needs { scans, writable }
    }

    /// A command: run now, or held until the shell has answered what it
    /// needs first (§9.3).
    fn hold(&mut self, command: Command, tx: &mut Tx) -> Result<Reply> {
        let look_for = self.look_for(&command);
        let looking = !look_for.is_empty();
        if looking {
            tx.effects.push(Effect::LookFor { folders: look_for });
        }
        self.held = Some(Held {
            command,
            looking,
            asked: false,
            reads: BTreeSet::new(),
            destination: None,
            saving: false,
        });
        self.go_on(tx)
    }

    /// The held command, as the shell answers: what it needs next is asked
    /// for once its folders are looked for, and it runs once it has
    /// everything, its reply the reply to the last answer. Until then each
    /// answer's is [`Reply::Pending`].
    fn go_on(&mut self, tx: &mut Tx) -> Result<Reply> {
        let Some(mut held) = self.held.take() else {
            return Ok(Reply::Done);
        };
        if !held.looking && !held.asked {
            self.ask_first(&mut held, tx);
        }
        if held.ready() {
            return self.command(held.command, tx);
        }
        self.held = Some(held);
        Ok(Reply::Pending)
    }

    /// Ask for what a held command needs once its folders are looked for.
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
        if let Some(folder) = needs.writable {
            tx.effects.push(Effect::CheckDestination {
                folder: folder.clone(),
            });
            held.destination = Some(folder);
        }
        // Removed from the library, a scan is forgotten: what it has still
        // to save goes first.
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

    // ---- lookups ------------------------------------------------------------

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

    /// Why a library scan's files aren't loaded: its saved state can't be
    /// read, or the shell hasn't read them yet.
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

    /// The open scan, and its open variant.
    fn opened(&self) -> Result<(&ScanId, &ScanDocs, &Variant)> {
        let (scan, variant) = self.open.as_ref().ok_or(CommandError::NoOpenScan)?;
        let docs = self.docs.get(scan).ok_or(CommandError::NoOpenScan)?;
        Ok((
            scan,
            docs,
            docs.variant(variant).ok_or(CommandError::NoOpenScan)?,
        ))
    }

    /// The open scan and variant, to change its frames: not while it's
    /// offline (FR-LIB-11).
    fn editing(&self) -> Result<(&ScanId, &ScanDocs, &Variant)> {
        let (scan, docs, v) = self.opened()?;
        self.ensure_online(scan)?;
        Ok((scan, docs, v))
    }

    /// A scan's frames are out of reach while it's offline (FR-LIB-11).
    fn ensure_online(&self, scan: &ScanId) -> Result<()> {
        if self.offline.contains(scan) {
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

    // ---- commands -----------------------------------------------------------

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
            Command::CreateRecipe { name, steps } => self.create_recipe(&name, steps, tx),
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
            } => {
                tx.effects.push(Effect::ReadImport {
                    path,
                    target,
                    setup,
                    recipe,
                    scan_date,
                    settings,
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
                Ok(Reply::Done)
            }
            Command::ScanFolder { path } => {
                tx.effects.push(Effect::ListFolder { path });
                Ok(Reply::Pending)
            }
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
            Command::ApplyAction { frame, action } => self.apply_action(&frame, action, tx),
            Command::DetectAgain { frames } => self.detect_again(&frames, tx),
            Command::FlipScan { frame } => self.flip_scan(&frame, tx),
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
            Command::Sync {
                from,
                frames,
                groups,
            } => self.sync(&from, &frames, groups, tx),
            Command::ApplyGeometry { from, frames } => self.apply_geometry(&from, &frames, tx),
            Command::Undo { frame, run } => self.undo(&frame, true, run, tx),
            Command::Redo { frame, run } => self.undo(&frame, false, run, tx),
            Command::SetActiveFrame { frame } => self.set_active_frame(&frame, tx),
        }
    }

    // ---- facts --------------------------------------------------------------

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
            } => {
                self.scan_entry(&scan)
                    .ok_or_else(|| not_found(Thing::Scan, &scan))?;
                // Another scan's state: the folder isn't this scan's any more,
                // as one with none isn't, and nothing of it is taken or
                // written over. "Locate…" says whose it is (FR-LIB-11).
                if file.scan.id != scan {
                    self.set_offline(&scan, true, tx);
                    return Ok(Reply::Done);
                }
                self.load(&scan, *file, variants, tx);
                self.kept_in(scan.clone(), kept_at, tx);
                self.take_files(&scan, &files, tx);
                self.find_flats(tx);
                Ok(Reply::Done)
            }
            Fact::LookedFor { gone } => {
                for scan in gone {
                    if self.scan_entry(&scan).is_some() {
                        self.set_offline(&scan, true, tx);
                    }
                }
                Ok(Reply::Done)
            }
            // A held command may have waited for it.
            Fact::SavedAll => Ok(Reply::Done),
            Fact::KeptAt { scan, at } => {
                self.kept_in(scan, at, tx);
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
            Fact::ExportFrameEnded {
                job,
                frame,
                outcome,
            } => {
                tx.events.push(Event::FrameExported {
                    job,
                    frame: frame.clone(),
                    outcome: outcome.clone(),
                });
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
            Fact::ScanUnavailable { scan } => {
                self.scan_entry(&scan)
                    .ok_or_else(|| not_found(Thing::Scan, &scan))?;
                self.set_offline(&scan, true, tx);
                Ok(Reply::Done)
            }
            Fact::FoldersChecked { folders } => {
                let again = std::mem::take(&mut self.folder_look) == FolderLook::Again;
                for FolderCheck {
                    scan,
                    folder,
                    there,
                    files,
                } in folders
                {
                    self.folder_checked(&scan, &folder, there, files.as_deref(), tx);
                }
                self.find_flats(tx);
                // Their flat-field files too: one gone is left out of the
                // renders, and says so, rather than failing them.
                tx.effects.push(Effect::CheckFlats {
                    flats: self.flats_in_use(),
                });
                self.save_again(tx);
                if again {
                    self.check_folders(tx);
                }
                Ok(Reply::Done)
            }
            Fact::FlatsBeside { flats } => {
                for FlatBeside { scan, beside, .. } in flats {
                    // A scan gone, or without a setup, since it was asked about: nothing to point.
                    let _ = self.relink_flat(&scan, beside, tx);
                }
                Ok(Reply::Done)
            }
            Fact::ScanUnreadable { scan, problem } => self.scan_unreadable(scan, problem, tx),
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
                    // The two change places again: the scan's own settings
                    // back where they were, the earlier ones aside as before.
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
                blanks,
            } => Ok(self.analysed(&scan, &variant, rev, base, exposure, roll, blanks, tx)),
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
            } => {
                self.detected(scan, &variant, rev, frame, corners, edges, tx);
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

    // ---- finishing ------------------------------------------------------------

    /// Turn what the input changed into events and effects.
    fn finish(&mut self, tx: &mut Tx) {
        let changed: Vec<RollEntry> = tx
            .rolls
            .iter()
            .filter_map(|id| self.rolls.iter().find(|r| &r.meta.id == id).cloned())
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
        if tx.view {
            let offline = &self.offline;
            let view = query::view(&self.rolls, &|s: &ScanId| offline.contains(s), &self.query);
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
        // A scan's analyses and renders wait until the shell has said
        // whether its flat-field file is there: none starts with one that's
        // gone, to fail (§9.6).
        let mut work = std::mem::take(&mut self.waiting);
        let asked = std::mem::take(&mut tx.work);
        // Its frames' files don't wait: their embedded previews need no
        // flat-field (FR-IMP-03).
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
        // The import being set up, when it or the setups it's made from changed.
        if tx.import || tx.dirty.contains(&DocRef::Setups) {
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
        self.check_new_flats(tx);
    }

    /// A document as the core has it now: what the shell writes for an
    /// [`Effect::Write`]. `None` once it's gone (a scan removed from the
    /// library, a variant deleted).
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
            DocRef::Scan { scan } => Doc::Scan {
                folder: self.folder(scan)?,
                file: Box::new(self.docs.get(scan)?.file.clone()),
            },
            DocRef::Variant { scan, variant } => Doc::Variant {
                folder: self.folder(scan)?,
                scan: scan.clone(),
                variant: self.docs.get(scan)?.variant(variant)?.clone(),
            },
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
