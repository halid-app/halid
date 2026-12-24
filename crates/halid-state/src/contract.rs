//! The contract between the UI and the backend (§9.3); `contract.gen.ts` is generated from it.

use std::collections::BTreeMap;
use std::path::PathBuf;

pub use halid_core::blank::Blank;
pub use halid_core::detect::Surface;
use halid_core::edges::{CornersFit, CornersHold, Edges};
use halid_core::geometry::{Corners, Crop, CropHold, FrameLayout, ScanOptics, ViewTurn};
use halid_core::levels::Levels;
use halid_core::model::{
    BaseSettings, CatalogStock, Date, DateTime, ExportPreset, ExportPresetsFile, FilmSize,
    FilmType, Format, FrameEdit, FrameId, KeyMapFile, KeyOverride, LevelsSettings, LibraryFile,
    Pick, Preferences, PreferencesFile, Process, Recipe, RecipesFile, RollEntry, RollId, RollMeta,
    Scan, ScanFile, ScanFrame, ScanId, ScanSetup, SetupsFile, ShotDates, Stock, StockAxis,
    StocksFile, StripState, Variant, VariantId, VariantLook, VariantMeta,
};
pub use halid_core::model::{Exposure, RawFile, RawIdentity};
use halid_core::neutral::NeutralAxis;
use halid_core::{FlatWarning, Geometry, LabConfig, LabControl, LabCorrection};
use serde::{Deserialize, Serialize};

use crate::controls::{Control, ControlSpec, Op, PasteGroup, Scope, Values};
use crate::export::{ExportBlock, ExportOffer, ExportPlan, ExportScope};
use crate::jobs::{ExportJob, FrameOutcome, JobId, JobView};
use crate::query::{LibraryQuery, LibraryView};
use crate::suggest::NameField;
use crate::template::{NamePreview, TokenSpec};
use crate::verdict::Verdict;

#[cfg(feature = "ts")]
use ts_rs::TS;

/// The core's commands (§9.3); one needing I/O first is held until the shell has answered.
// One per user action, boxed on its way to the engine thread: ImportScan's size doesn't matter.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Command {
    /// The whole state again, as one batch: at start-up, or to resync after a missed batch.
    Snapshot,
    GetCatalog,
    /// A flat-field frame's exposure, and against a folder's frames when given (FR-LENS-03).
    CheckFlat {
        flat: PathBuf,
        folder: Option<PathBuf>,
    },
    ExportKeyMap {
        path: PathBuf,
    },
    /// Nothing changes: the UI takes what it can with `SetKeyMap`.
    ReadKeyMap {
        path: PathBuf,
    },
    /// The open scan's camera, as its first frame names it: for Copy diagnostics (FR-HELP-05).
    ScanCamera,
    /// Without `settings`, a folder that has some is refused (FR-IMP-09) and nothing changes.
    ImportScan {
        path: PathBuf,
        target: ImportTarget,
        setup: Option<SetupDraft>,
        recipe: Option<String>,
        scan_date: Option<Date>,
        settings: Option<SettingsChoice>,
        /// The roll went in upside down: the new scan starts turned 180° (FR-GEO-12).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
        upside_down: bool,
    },
    /// Bring back the scan's earlier settings of `name` (FR-DATA-08); its own are set aside.
    BringBack {
        scan: ScanId,
        name: String,
    },
    /// "Locate…" (FR-LIB-11): `scan`'s folder is now `path`; the core decides.
    RelinkScan {
        scan: ScanId,
        path: PathBuf,
    },
    /// On window focus (FR-LIB-11, FR-DATA-09); replies at once, the shell looking off its thread.
    CheckScans,
    /// A scan's files changed elsewhere while it had changes to save (FR-DATA-09): write those over them.
    KeepMine {
        scan: ScanId,
    },
    /// The same, read again from its folder: the changes not saved go.
    TakeTheirs {
        scan: ScanId,
    },
    /// List a folder before importing it (FR-IMP-01, -02); one without RAW files is refused.
    ScanFolder {
        path: PathBuf,
    },
    /// Every scan folder under `path` with saved settings (FR-LIB-15), shown before anything is added.
    FindScans {
        path: PathBuf,
    },
    /// The search stops, if it hasn't ended, and what it found goes.
    CloseFindScans,
    /// What the search found to add or relink; replies at once, the shell reading off its thread.
    AddFoundScans,
    /// Start over a scan whose saved state is damaged with no good copy (NFR-REL-02).
    StartOver {
        scan: ScanId,
    },
    /// The earlier settings start over set aside in a scan's folder (FR-DATA-08).
    EarlierSettings {
        scan: ScanId,
    },
    /// A region normalised in the final view (FR-LAB-18); without `apply`, nothing changes.
    PickNeutral {
        frame: FrameId,
        region: Crop,
        apply: bool,
    },
    /// A region normalised in the capture (FR-CONV-03); without `apply`, nothing changes.
    SampleBase {
        frame: FrameId,
        region: Crop,
        apply: bool,
    },
    /// The result arrives as [`Event::LibraryView`], and again whenever the library changes.
    SetLibraryQuery {
        query: LibraryQuery,
    },
    SuggestRollName {
        stock: Option<Stock>,
        shot: ShotDates,
    },
    /// What a roll's camera or lens field offers (FR-LIB-06); `roll`, the one edited, left out.
    SuggestNames {
        field: NameField,
        typed: String,
        roll: Option<RollId>,
    },
    UpdateRollMeta {
        roll: RollId,
        patch: RollPatch,
    },
    /// The core gives it its ID, from the name (FR-LIB-03).
    AddCustomStock {
        name: String,
        process: Process,
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        iso: Option<u32>,
    },
    /// All of them at once (FR-DATA-06).
    SetPreferences {
        preferences: Preferences,
    },
    /// One, through its control (the Preferences sheet).
    SetPreference {
        control: Control,
        op: Op,
    },
    /// All of them (FR-KEY-06), kept as they are: what they mean is the UI's.
    SetKeyMap {
        overrides: Vec<KeyOverride>,
    },
    /// The setup library (FR-LENS-02); scans keep their own copies, so none of these changes one.
    CreateSetup {
        name: String,
    },
    UpdateSetup {
        setup: String,
        patch: SetupPatch,
    },
    SetSetupFlat {
        setup: String,
        flat: Option<PathBuf>,
    },
    DeleteSetup {
        setup: String,
    },
    /// "Change setup…"; without `apply`, nothing changes and the reply says what would.
    SetScanSetup {
        scan: ScanId,
        setup: String,
        apply: bool,
    },
    /// The scan keeps its copy over the edited setup, not asked again until the next edit.
    KeepScanSetup {
        scan: ScanId,
    },
    /// Recipes (FR-ADJ-06); variants keep their own copies, so none of these changes one.
    /// A new recipe of an open frame's own steps, the ones its film has: D and K only on B&W.
    CreateRecipe {
        name: String,
        from: FrameId,
    },
    UpdateRecipe {
        recipe: String,
        patch: RecipePatch,
    },
    DeleteRecipe {
        recipe: String,
    },
    /// A change to the whole variant, undone as its own settings are (§5.3).
    SetVariantRecipe {
        scan: ScanId,
        variant: VariantId,
        recipe: Option<String>,
    },
    /// Export presets (FR-EXP-08); none of these changes the settings in use.
    CreateExportPreset {
        name: String,
    },
    RenameExportPreset {
        preset: String,
        name: String,
    },
    SaveExportPreset {
        preset: String,
    },
    DeleteExportPreset {
        preset: String,
    },
    /// Every export setting becomes the preset's; `None` leaves them as they are.
    ChooseExportPreset {
        preset: Option<String>,
    },
    /// "Locate…": where a scan's missing flat-field file is now.
    RelinkFlat {
        scan: ScanId,
        flat: PathBuf,
    },
    CreateVariant {
        scan: ScanId,
        from: VariantSource,
        name: Option<String>,
    },
    /// A variant's own settings, open or not.
    GetVariant {
        scan: ScanId,
        variant: VariantId,
    },
    /// The roll page's variant (FR-LIB-13): it arrives as [`Event::RollVariant`], and again whenever it changes.
    SetRollVariant {
        variant: Option<Pick>,
    },
    VariantControl {
        scan: ScanId,
        variant: VariantId,
        control: Control,
        op: Op,
    },
    RenameVariant {
        scan: ScanId,
        variant: VariantId,
        name: String,
    },
    /// Not a scan's last one; without `apply`, nothing changes and the reply says what would.
    DeleteVariant {
        scan: ScanId,
        variant: VariantId,
        apply: bool,
    },
    SetPick {
        roll: RollId,
        pick: Pick,
    },
    /// Files are never deleted (FR-LIB-02); without `apply`, the reply only says what would go.
    RemoveFromLibrary {
        target: RemoveTarget,
        apply: bool,
    },
    /// Undo or redo the last deleted variant (the roll page's Ctrl Z).
    LibraryUndo,
    LibraryRedo,
    /// A new import lets the last one's folder go; leaving the import doesn't, to come back to.
    CloseFolder,
    ChangeImport {
        patch: ImportPatch,
    },
    /// [`ImportView::check`] has the answer once it's in; one checked before isn't again.
    CheckImportFlat,
    /// A full snapshot arrives as [`Event::ScanOpened`].
    OpenScan {
        scan: ScanId,
        variant: VariantId,
    },
    CloseScan,
    ApplyAction {
        frame: FrameId,
        action: Action,
        /// The frame the cursor moves on to with it, as Edit's accept and skip do: an undo there
        /// takes it back, while nothing has changed since (FR-LAB-11).
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        moves_to: Option<FrameId>,
    },
    /// Keep a frame's settings to paste (FR-ROLL-01), for the session.
    CopySettings {
        frame: FrameId,
    },
    /// The groups given, or the last ones (every group at first); one change (FR-ROLL-02).
    Paste {
        frames: Vec<FrameId>,
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        groups: Option<Vec<PasteGroup>>,
    },
    /// Several frames as one change: the frames on show (FR-LAB-14) or the selection (FR-ROLL-03).
    Decide {
        frames: Vec<FrameId>,
        decision: Decision,
        /// The frame the cursor moves on to with it, as accept strip does: an undo there takes it
        /// back, while nothing has changed since (FR-LAB-11).
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        moves_to: Option<FrameId>,
    },
    /// As a paste takes them, from that frame; the clipboard stays as it is (FR-ROLL-03).
    Sync {
        from: FrameId,
        frames: Vec<FrameId>,
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        groups: Option<Vec<PasteGroup>>,
    },
    /// The crop goes as a share of the straightened frame; each keeps its corners (FR-GEO-08).
    ApplyGeometry {
        from: FrameId,
        frames: Vec<FrameId>,
    },
    /// Crop mode's draft (FR-GEO-02); `drawn_in` is the view's turn when drawn. Nothing changes.
    FitCrop {
        frame: FrameId,
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        crop: Option<Crop>,
        #[serde(default)]
        hold: CropHold,
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        drawn_in: Option<ViewTurn>,
    },
    /// The corners mode's draft, TL TR BR BL normalised in the capture view (FR-GEO-09).
    FitCorners {
        frame: FrameId,
        corners: [[f32; 2]; 4],
        hold: CornersHold,
        how: CornersFit,
    },
    /// "Detect frame again" (FR-GEO-01): corners placed by hand go; one change.
    DetectAgain {
        frames: Vec<FrameId>,
    },
    /// "Flip the whole scan" (FR-GEO-03): frames flipped by hand keep their look.
    FlipScan {
        frame: FrameId,
    },
    /// "Turn the whole scan 180°" (FR-GEO-12): every frame turns, its own turns kept.
    TurnScan {
        frame: FrameId,
    },
    Undo {
        frame: FrameId,
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        only: Option<Only>,
    },
    Redo {
        frame: FrameId,
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        only: Option<Only>,
    },
    /// The UI owns the cursor; this writes it through so reopening returns to it (FR-DATA-04).
    SetActiveFrame {
        frame: FrameId,
    },
    NamePreview {
        frame: FrameId,
    },
    /// Changes nothing; a scan not loaded is read first (the library's `Ctrl+E`).
    PlanExport {
        scan: ScanId,
        variant: VariantId,
        scope: ExportScope,
    },
    /// The plan is made again and the job takes all it needs now, so no later change alters it.
    Export {
        scan: ScanId,
        variant: VariantId,
        offer: ExportOffer,
    },
    /// A waiting one is dropped, the running one stops after the frames being written.
    CancelJob {
        job: JobId,
    },
    CancelAll,
    /// A finished job's frames not written, as a new job with its names and settings ([`Reply::ExportStarted`]).
    RetryJob {
        job: JobId,
    },
    ClearJobs,
    GpuFixtures,
    ReportGpu {
        report: GpuReport,
    },
}

/// Fields left out stay; an empty lens, or a magnification of 0, is none.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct SetupPatch {
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lens: Option<String>,
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnification: Option<f32>,
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub k1: Option<f32>,
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirrored: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct RecipePatch {
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// An open frame whose steps it takes, as `CreateRecipe` does.
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<FrameId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct SetupView {
    #[serde(flatten)]
    #[cfg_attr(feature = "ts", ts(flatten))]
    pub setup: ScanSetup,
    /// The library's scans made with it.
    pub scans: u32,
    /// The newest of their scan dates.
    pub last_used: Option<Date>,
    /// The newest scan's folder, which a new flat-field is checked against.
    pub folder: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FlatState {
    /// There, its exposure not checked yet: scans render with it.
    Found,
    /// Well exposed.
    Ok,
    /// Clipped or underexposed: its warnings.
    Warned {
        warnings: Vec<FlatWarning>,
    },
    /// Not there, or not readable: scans render without it.
    Missing,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FolderToCheck {
    pub scan: ScanId,
    pub folder: PathBuf,
    /// What the folder's RAW files are matched to; `None` for a scan the core hasn't read.
    pub frames: Option<Vec<ScanFrame>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct SampleJob {
    pub scan: ScanId,
    pub variant: VariantId,
    pub source: Source,
    pub look: VariantLook,
    pub lab: LabConfig,
    pub frame: RenderFrame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SampleProblem {
    /// The roll's base or levels aren't known yet: its analysis is still running.
    NotAnalysed,
    Unreadable {
        problem: FileProblem,
    },
    EmptyRegion,
}

/// A flat-field file as its setup names it, and where else it may be, likeliest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FlatGuess {
    pub scan: ScanId,
    pub flat: PathBuf,
    pub places: Vec<PathBuf>,
}

/// A scan's flat-field file found at one of its [`FlatGuess`]'s places.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FlatFound {
    pub scan: ScanId,
    pub at: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FlatCheck {
    pub flat: PathBuf,
    pub state: FlatState,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GpuReport {
    /// No WebGL2, or no renderer could be made on it.
    Unavailable {
        reason: String,
    },
    /// Read-back pixels of [`Command::GpuFixtures`], 8-bit RGBA, rows top first.
    SelfTest {
        renderer: String,
        ms: f32,
        c41: Vec<u8>,
        bw: Vec<u8>,
    },
    /// The renderer's context was lost.
    Lost,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GpuStatus {
    /// Not reported yet.
    Untested,
    Unavailable {
        reason: String,
    },
    /// How close the renderer came to the CPU in ΔE2000, and whether within §12's limits.
    Tested {
        renderer: String,
        ms: f32,
        mean: f32,
        max: f32,
        passed: bool,
    },
    Lost,
}

/// Where previews render (FR-VIEW-05): Edit's frame on the GPU, or JPEGs from the CPU.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct PreviewMode {
    pub gpu: bool,
    /// On the CPU though the setting asks for the GPU: the header says CPU PREVIEW.
    pub fallback: bool,
    pub status: GpuStatus,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct GpuPatch {
    pub density: Vec<u8>,
    pub look: Vec<u8>,
}

/// What the core starts from: the files the shell read at start-up.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase", default)]
pub struct Init {
    pub library: LibraryFile,
    pub custom_stocks: Vec<Stock>,
    pub setups: Vec<ScanSetup>,
    pub recipes: Vec<Recipe>,
    pub recipe_by_stock: BTreeMap<String, String>,
    pub export_presets: Vec<ExportPreset>,
    pub preferences: Preferences,
    pub keymap: Vec<KeyOverride>,
}

/// The facts the shell reports: results of file I/O and background work.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Fact {
    /// The library read: the core asks for what start-up does.
    Started,
    /// A scan's files, and the RAW files in its folder now, which its frames match (FR-DATA-07).
    ScanLoaded {
        scan: ScanId,
        file: Box<ScanFile>,
        variants: Vec<Variant>,
        files: Vec<RawFile>,
        kept_at: Option<PathBuf>,
        stamps: Stamps,
    },
    /// A scan's folder is missing, or isn't its own (FR-LIB-11).
    ScanUnavailable {
        scan: ScanId,
        /// The topmost folder of its path that's gone; none when its folder is there.
        gone: Option<PathBuf>,
    },
    /// The scans whose folders are gone, of those looked for.
    LookedFor {
        gone: Vec<GoneScan>,
    },
    /// The open scan's folder, looked for after a command: `gone` is the topmost folder of its path that's gone.
    LookedAfter {
        scan: ScanId,
        folder: PathBuf,
        gone: Option<PathBuf>,
    },
    /// Which scans' folders are there: the core decides what follows.
    FoldersChecked {
        folders: Vec<FolderCheck>,
    },
    /// The scan doesn't open, and nothing is written there (NFR-REL-02).
    ScanUnreadable {
        scan: ScanId,
        problem: StateProblem,
    },
    /// The folder chosen for `scan`, and where other offline scans would be if they moved too.
    Relink {
        scan: ScanId,
        chosen: Box<FoundFolder>,
        others: Vec<FoundScan>,
    },
    /// `beside`: its parent's folders, its own among them, with their RAW file counts.
    FolderFound {
        path: PathBuf,
        files: Vec<String>,
        settings: Option<FolderSettings>,
        beside: Vec<Neighbour>,
    },
    /// How many files of the folder read at `rev` have been read.
    FolderProgress {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        read: u32,
    },
    /// Every RAW file of the folder read at `rev`, at a glance, in any order.
    FolderRead {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        files: Vec<RawGlance>,
    },
    /// How many folders the search at `rev` has looked in, and how many with settings it found.
    FindProgress {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        looked: u32,
        found: u32,
    },
    /// Every folder with settings under the one searched at `rev`, in path order.
    ScansFound {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        looked: u32,
        found: Vec<SettingsFound>,
    },
    /// The folders to add, read as an import reads them; `restored`, files back from their `.bak`.
    FoundRead {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        folders: Vec<FoundFolder>,
        restored: Vec<PathBuf>,
    },
    /// A folder to import, read: its files and the state it carries.
    Import(Box<FolderImport>),
    /// A frame rendered at `rev`, from a capture of this full-resolution size (§9.4).
    Rendered {
        scan: ScanId,
        variant: VariantId,
        frame: FrameId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        stats: RenderStats,
        capture: [u32; 2],
    },
    /// Saving a document failed: a full disk, a folder that went away.
    SaveFailed {
        doc: DocRef,
        problem: SaveProblem,
    },
    /// The file is still there, and would come back.
    VariantNotDeleted {
        scan: ScanId,
        variant: VariantId,
        problem: SaveProblem,
    },
    /// The fallback a scan's state was read from (FR-DATA-02); `None` once it's in its folder again.
    KeptAt {
        scan: ScanId,
        at: Option<PathBuf>,
    },
    /// A scan's or a variant's file saved, and what it holds now; for a scan, the fallback it went to (FR-DATA-02), `None` in its folder.
    Saved {
        doc: DocRef,
        stamp: Stamp,
        kept_at: Option<PathBuf>,
    },
    /// Not saved: the file changed since it was last read or written here (FR-DATA-09), and holds `stamp`.
    ChangedElsewhere {
        doc: DocRef,
        stamp: Stamp,
    },
    /// A scan's files as they are now; none when they couldn't be read.
    SavedChecked {
        scan: ScanId,
        rev: u64,
        stamps: Option<Stamps>,
    },
    /// Everything still to save is saved, or was tried: what failed is reported on its own.
    SavedAll,
    /// Damaged files came back from their `.bak` (NFR-REL-02), which now stands in their place.
    Restored {
        files: Vec<PathBuf>,
    },
    /// A damaged scan's folder's RAW files now, to make it anew from.
    StartingOver {
        scan: ScanId,
        files: Vec<RawFile>,
    },
    /// A flat-field frame checked (FR-LENS-03).
    FlatChecked {
        check: FlatReport,
    },
    /// The key map written to `path`, or why it couldn't be.
    KeyMapWritten {
        path: PathBuf,
        problem: Option<FileProblem>,
    },
    /// What a key map file holds, or why it can't be read.
    KeyMapRead {
        overrides: Vec<KeyOverride>,
        problem: Option<StateProblem>,
    },
    /// Why a sample of `scan`'s frame of `file` couldn't be taken.
    SampleFailed {
        scan: ScanId,
        file: String,
        problem: SampleProblem,
    },
    /// The camera a RAW file's metadata names.
    CameraRead {
        camera: Option<String>,
    },
    /// The newest saved first.
    EarlierRead {
        earlier: Vec<EarlierSettings>,
    },
    /// A folder's state set aside, or why it couldn't be: nothing moved then.
    SetAside {
        folder: PathBuf,
        problem: Option<FileProblem>,
    },
    /// Read without changing anything; none when there are none of that name.
    EarlierPeeked {
        scan: ScanId,
        name: String,
        settings: Option<FolderSettings>,
        files: Vec<String>,
    },
    /// The folder as it is now, and what the scan's own settings were set aside as.
    BroughtBack {
        scan: ScanId,
        name: String,
        path: PathBuf,
        files: Vec<RawFile>,
        state: FolderState,
        set_aside: Option<String>,
        kept_at: Option<PathBuf>,
        restored: Vec<PathBuf>,
    },
    /// Earlier settings couldn't be brought back: nothing moved.
    NotBroughtBack {
        folder: PathBuf,
        problem: FileProblem,
    },
    /// The base and levels leave out the frames found blank (FR-LAB-19).
    Analysed {
        scan: ScanId,
        variant: VariantId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        base: Option<[f32; 3]>,
        /// In stops from the roll's, where it differs: what each frame's base follows (FR-CONV-02).
        exposure: BTreeMap<FrameId, f32>,
        roll: Option<Levels>,
        /// The roll's own, when clear (FR-LVL-07).
        neutral_axis: Option<NeutralAxis>,
        /// The analysis's, when `roll` took it for want of its own.
        stock_axis: Option<StockAxis>,
        blanks: Vec<FoundBlank>,
    },
    /// What an import's progress counts (FR-IMP-04).
    FrameRead {
        scan: ScanId,
        frame: FrameId,
        problem: Option<FileProblem>,
    },
    /// A frame couldn't be rendered at `rev` (NFR-REL-03).
    RenderFailed {
        scan: ScanId,
        variant: VariantId,
        frame: FrameId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        problem: FileProblem,
    },
    /// The analysis at `rev` found no film base and levels.
    AnalysisFailed {
        scan: ScanId,
        variant: VariantId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        problem: AnalysisProblem,
    },
    /// `Unsure` when it needs a check, `None` with no film; `edges` in full-resolution pixels.
    FrameDetected {
        scan: ScanId,
        variant: VariantId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        frame: FrameId,
        corners: Option<Corners>,
        edges: Edges,
        /// The rebate outside it clips in the RAW: the scan was made too bright (§4).
        base_clips: bool,
    },
    /// Mean `N` per channel with the frame's levels and no Lab steps (FR-LAB-18).
    NeutralSampled {
        scan: ScanId,
        variant: VariantId,
        frame: FrameId,
        n: [f32; 3],
        apply: bool,
    },
    /// What the region lies on, and its base when there is film (FR-CONV-03).
    BaseSampled {
        scan: ScanId,
        variant: VariantId,
        frame: FrameId,
        on: Surface,
        base: Option<[f32; 3]>,
        apply: bool,
    },
    /// Whether each is there ([`FlatState::Found`] or missing), then how each one there is exposed.
    FlatsChecked {
        flats: Vec<FlatCheck>,
    },
    /// Found near their RAW files, not where their setups say: the scans point to them now.
    FlatsFound {
        flats: Vec<FlatFound>,
    },
    /// The import's flat-field checked against its folder at `rev`.
    ImportFlatChecked {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        check: FlatReport,
    },
    /// The folder, or its nearest existing parent when it isn't there yet; `existing`: the names asked for that are there.
    DestinationChecked {
        folder: PathBuf,
        writable: bool,
        existing: Vec<String>,
    },
    /// The shell started writing a frame of an export.
    ExportFrameStarted {
        job: JobId,
        frame: FrameId,
    },
    /// A frame of an export ended.
    ExportFrameEnded {
        job: JobId,
        frame: FrameId,
        outcome: FrameOutcome,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ScanToLoad {
    pub scan: ScanId,
    pub folder: PathBuf,
}

/// Computed in Rust on a subsample (§9.4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct RenderStats {
    /// Per output channel, equal bins over the encoded range; end bins exclude clipped pixels.
    pub histogram: Vec<Vec<f32>>,
    /// Share of pixels clipped at black and at white, 0–1.
    pub clip_low: f32,
    pub clip_high: f32,
    /// Mean tone relative to middle grey, in EV.
    pub ev: f32,
    /// The levels the render used, which locking takes (FR-LVL-03); none for the negative view.
    pub levels: Option<Levels>,
    /// The levels in use with the fine-tune on top, which Edit's levels view marks.
    pub points: Option<Levels>,
    /// Per channel, of the uncorrected density, 0 to 2.2 D: what Edit's levels view draws on.
    pub density: Vec<Vec<f32>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(tag = "kind", content = "input", rename_all = "camelCase")]
pub enum Input {
    Command(Command),
    Fact(Fact),
}

/// The step sizes and the ×4 come from the preferences; the UI never computes a correction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Action {
    /// D, C, M, Y or K up or down a step; `coarse` (Shift) gives ×4.
    Step {
        control: LabControl,
        direction: Direction,
        coarse: bool,
        /// The key held, or pressed again quickly, on the same frame.
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        run: Option<RunId>,
    },
    /// Accept, from any state; a skipped frame is unskipped (FR-LAB-06).
    Accept,
    /// Accepted ↔ open; a skipped frame unskips.
    ToggleAccept,
    /// Skip, or unskip back to its open state (FR-LAB-08).
    ToggleSkip,
    /// The previous frame's steps (FR-LAB-09).
    CopyPrevious,
    /// Steps back to auto (FR-LAB-10).
    Reset,
    /// The frame's steps on every other frame not accepted or skipped (FR-LAB-09).
    ApplyToRemaining,
    /// A variant's setting changes every frame's; a preference is `set_preference`'s.
    Control {
        control: Control,
        op: Op,
        /// The run it is a step of: a drag, or a key's, as `Step`'s.
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        run: Option<RunId>,
    },
    /// `Ctrl+⌫`: every correction off but the geometry.
    ResetCorrections,
    /// C, M and Y back to 0 ("Reset colour").
    ResetColour,
    /// The black and white points by hand back to 0 (fine-tune off).
    ResetFineTune,
    /// Normalised in the frame view (§9.4), at the format's aspect inside the picture (FR-GEO-02).
    SetCrop {
        crop: Crop,
    },
    /// The largest crop again.
    ResetCrop,
    /// TL, TR, BR, BL normalised in the capture view (FR-GEO-01); they may teach too (FR-GEO-11).
    PlaceCorners {
        corners: [[f32; 2]; 4],
    },
    /// Teach the run of the roll the frame's size, or stop (FR-GEO-11).
    TeachRoll,
}

impl Action {
    pub fn run(&self) -> Option<RunId> {
        match self {
            Action::Step { run, .. } | Action::Control { run, .. } => *run,
            Action::Accept
            | Action::ToggleAccept
            | Action::ToggleSkip
            | Action::CopyPrevious
            | Action::Reset
            | Action::ApplyToRemaining
            | Action::ResetCorrections
            | Action::ResetColour
            | Action::ResetFineTune
            | Action::SetCrop { .. }
            | Action::ResetCrop
            | Action::PlaceCorners { .. }
            | Action::TeachRoll => None,
        }
    }
}

/// What several frames take at once: a skipped one is accepted only once it's unskipped (§5.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum Decision {
    /// Those not skipped.
    Accept,
    /// Those not skipped open when they're all accepted, else they're accepted.
    ToggleAccept,
    /// All open when they're all skipped, else all skipped.
    ToggleSkip,
}

/// What an undo or redo may take; without it, the newest change (FR-LAB-11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum Only {
    /// The change that run made: how Edit's modes undo their own steps.
    Run(RunId),
    /// An accept or a skip, or one taken back: Review's undo (FR-LAB-20).
    Decision,
}

/// The change an undo or redo took back or brought back, for its message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Change {
    /// An accept, a skip, or one taken back (FR-LAB-06, -08).
    Accept,
    Skip,
    Unaccept,
    Unskip,
    /// The Lab steps alone, by as much on every frame, as the user reads them (FR-LAB-05).
    Steps {
        by: LabCorrection,
    },
    /// Any other change to frames.
    Frames,
    /// The variant's own settings, which every frame has.
    Variant,
}

/// A run of changes, as the UI numbers it: one step to undo (FR-LAB-11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(transparent)]
pub struct RunId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Increase,
    Decrease,
}

/// A field left out stays; for `stock` and `seq`, `null` clears it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase", default)]
pub struct RollPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stock: Option<Option<Stock>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub format: Option<Format>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub shot: Option<ShotDates>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub seq: Option<Option<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub camera: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lens: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub notes: Option<String>,
}

/// `null` present is `Some(None)`: serde would read it as a missing field.
fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FolderCheck {
    pub scan: ScanId,
    /// The folder looked at: one the scan has left since, relinked, says nothing of it.
    pub folder: PathBuf,
    /// None while it's there; else the topmost folder of its path that's gone (FR-LIB-11).
    pub gone: Option<PathBuf>,
    /// Another scan's means it isn't this scan's folder any more; with none, its RAW files say (FR-LIB-11).
    pub holds: Option<ScanId>,
    /// What a read scan's frames are matched to again (FR-DATA-07); `None` when not listed.
    pub files: Option<Vec<RawFile>>,
}

/// A scan whose folder is gone, and the topmost folder of its path that is: a drive's own, when the drive isn't connected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct GoneScan {
    pub scan: ScanId,
    pub gone: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct UnreadableScan {
    pub scan: ScanId,
    pub problem: StateProblem,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FolderImport {
    pub path: PathBuf,
    /// In any order; the setup's flat-field among them if in the folder.
    pub files: Vec<RawFile>,
    pub target: ImportTarget,
    pub setup: Option<SetupDraft>,
    /// The recipe a new scan's first variant starts with, by name (FR-ADJ-06).
    pub recipe: Option<String>,
    pub scan_date: Option<Date>,
    pub state: FolderState,
    /// As the person chose (FR-IMP-09); none when the folder had none when listed.
    pub settings: Option<SettingsChoice>,
    /// When starting over: set aside before the folder is imported as new, and `state` is fresh.
    pub aside: Option<FolderSettings>,
    /// A new scan starts turned 180° (FR-GEO-12); one kept keeps its own.
    pub upside_down: bool,
}

/// The person's answer, when an import asked (FR-IMP-09).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum SettingsChoice {
    /// The scan and its roll come back as they were.
    Keep,
    /// Set aside in the folder, nothing deleted, and the folder imported as new.
    StartOver,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FolderState {
    /// None yet: a scan made from its RAW files.
    Fresh,
    /// Migrated first if they were older.
    Saved {
        scan: Box<ExistingScan>,
    },
    /// Never written over.
    Unreadable {
        problem: StateProblem,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StateProblem {
    /// Written by a newer version: schema `found`, this one reads up to `supported`.
    Newer {
        file: PathBuf,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        found: u64,
        supported: u32,
    },
    /// Damaged, and its `.bak` too, or it has none.
    Damaged {
        file: PathBuf,
    },
    /// There, but it can't be read: its permissions, a failing drive.
    Unreadable {
        file: PathBuf,
        problem: FileProblem,
    },
}

/// For the UI to word (NFR-REL-03); what the system said is in the log (FR-HELP-04).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum FileProblem {
    NotFound,
    NoPermission,
    DiskFull,
    ReadOnly,
    /// It isn't a RAW file the app reads, or it's damaged.
    NotRaw,
    Other,
}

impl FileProblem {
    pub fn of(e: &std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::NotFound => Self::NotFound,
            std::io::ErrorKind::PermissionDenied => Self::NoPermission,
            std::io::ErrorKind::StorageFull => Self::DiskFull,
            std::io::ErrorKind::ReadOnlyFilesystem => Self::ReadOnly,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SaveProblem {
    /// Writing its file failed.
    File {
        problem: FileProblem,
    },
    /// The file there is a newer version's, which this one doesn't write over (NFR-REL-02).
    Newer {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        found: u64,
        supported: u32,
    },
    /// Its scan's folder is gone (FR-LIB-11).
    FolderGone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FrameProblem {
    Unreadable {
        problem: FileProblem,
    },
    NotRendered {
        problem: FileProblem,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum AnalysisProblem {
    /// No frame showed the film base: the base eyedropper sets one (FR-CONV-03).
    NoBase,
}

/// The core reuses the setup with this name and flat-field, or saves a new one (FR-IMP-06).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct SetupDraft {
    pub name: String,
    pub flat: Option<PathBuf>,
    /// The film faced the camera emulsion side (FR-GEO-03); `None` keeps the setup's.
    pub mirrored: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ExistingScan {
    pub file: ScanFile,
    pub variants: Vec<Variant>,
    pub stamps: Stamps,
}

/// A file's content as the shell tells it apart (FR-DATA-09): equal while the file is unchanged.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
pub struct Stamp(pub String);

/// A scan's files as they were read or written: what tells a change made elsewhere.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Stamps {
    pub scan: Option<Stamp>,
    pub variants: BTreeMap<VariantId, Stamp>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FoundFolder {
    pub path: PathBuf,
    pub files: Vec<RawFile>,
    pub state: FolderState,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FoundScan {
    pub scan: ScanId,
    pub folder: FoundFolder,
}

/// A folder the search found with saved settings (FR-LIB-15), read without changing anything.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct SettingsFound {
    pub path: PathBuf,
    /// None when they can't be read, or for an M0 folder: its IDs are made when it's first read.
    pub ids: Option<SavedIds>,
    pub settings: FolderSettings,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct SavedIds {
    pub roll: RollId,
    pub scan: ScanId,
}

/// The search for scans under a folder (FR-LIB-15).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FindView {
    pub root: PathBuf,
    pub stage: FindStage,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FindStage {
    Looking {
        looked: u32,
        found: u32,
    },
    /// `adds` and `relinks`: what Add would do.
    Found {
        looked: u32,
        rolls: Vec<FoundRoll>,
        unreadable: Vec<UnreadableFound>,
        adds: u32,
        relinks: u32,
    },
    Adding {
        folders: u32,
    },
    /// `rolls`: new to the library; `left`: changed since they were found, so left as they are.
    Added {
        added: u32,
        relinked: u32,
        rolls: u32,
        left: u32,
    },
}

/// Its scans in path order; the rolls in the order their first scan was found.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FoundRoll {
    /// None for an M0 folder's, which becomes a roll of its own.
    pub roll: Option<RollId>,
    /// The library's name for it, or the one its first scan carries.
    pub name: String,
    pub in_library: bool,
    pub scans: Vec<FoundScanView>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FoundScanView {
    pub path: PathBuf,
    pub frames: u32,
    pub scanned: Option<Date>,
    /// When its settings were last saved, in seconds since 1970 (UTC).
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub saved: Option<u64>,
    pub verdict: FoundVerdict,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FoundVerdict {
    /// A scan the library doesn't have: added with its settings.
    Add,
    /// The library's, offline: its folder moved here, and Add relinks it (FR-LIB-11).
    Relink {
        from: PathBuf,
    },
    /// The library's, at this folder.
    InLibrary,
    /// The library's, whose own folder is there: this one is a copy.
    ElsewhereInLibrary {
        at: PathBuf,
    },
    /// The same scan as a folder found before it, which is the one taken.
    Copy {
        of: PathBuf,
    },
}

/// Never written to (NFR-REL-02).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct UnreadableFound {
    pub path: PathBuf,
    pub problem: StateProblem,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ImportTarget {
    /// Its ID is assigned on import: the `id` given here is ignored.
    NewRoll {
        meta: RollMeta,
    },
    /// Another scan of an existing roll (FR-VER-01).
    ExistingRoll {
        roll: RollId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum VariantSource {
    Duplicate {
        variant: VariantId,
    },
    Auto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RemoveTarget {
    Roll {
        roll: RollId,
    },
    Scan {
        scan: ScanId,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Response {
    /// The batch this input produced; the UI has caught up once it applied it.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: u64,
    pub outcome: Outcome,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(tag = "status", content = "value", rename_all = "camelCase")]
pub enum Outcome {
    Ok(Reply),
    Error(CommandError),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Reply {
    Done,
    /// What a roll's new details did to its frames (FR-LIB-13).
    RollUpdated {
        /// A new aspect: every frame renders with its crop at it.
        reformatted: bool,
        /// The variants that moved to `film_type`, the new stock's, from the old one's.
        moved: u32,
        film_type: FilmType,
    },
    /// `newer_setup`: its setup was edited since, which the scan asks about (FR-LENS-02).
    Opened {
        newer_setup: Option<NewerSetup>,
    },
    Catalog {
        formats: Vec<FormatInfo>,
        stocks: Vec<CatalogStock>,
        raw_extensions: Vec<String>,
        controls: Vec<ControlSpec>,
        tokens: Vec<TokenSpec>,
    },
    RollName {
        name: String,
        /// Its order among the rolls shot that day, when there are others.
        seq: Option<u32>,
        /// Only the stand-in, "Roll": nothing about the roll names it yet (FR-LIB-06).
        bare: bool,
    },
    /// The most likely first.
    Suggestions {
        names: Vec<String>,
    },
    Stock {
        stock: Stock,
    },
    /// Its peak is its brightest channel's, as a share of full scale (FR-LENS-03).
    FlatChecked {
        warnings: Vec<FlatWarning>,
        peak: f32,
        camera: Option<String>,
    },
    ScanCamera {
        camera: Option<String>,
    },
    Imported {
        roll: RollId,
        scan: ScanId,
    },
    /// Replied with the core's reply to the shell's answer; the UI never sees this.
    Pending,
    /// The newest saved first (FR-DATA-08).
    EarlierSettings {
        earlier: Vec<EarlierSettings>,
    },
    /// `set_aside`: what the scan's own settings were set aside as, if it had any.
    BroughtBack {
        roll: RollId,
        scan: ScanId,
        set_aside: Option<String>,
    },
    /// `wrote_state`: the folder had its RAW files but not its saved state, now written there.
    Relinked {
        scan: ScanId,
        others: Vec<ScanId>,
        wrote_state: bool,
    },
    /// Not applied: the steps it would set, as the user reads them (FR-LAB-05).
    NeutralPicked {
        steps: LabCorrection,
    },
    /// Not applied: what the region lies on; only the rebate can be used.
    BaseProbed {
        on: Surface,
        base: Option<[f32; 3]>,
    },
    /// As the frame would keep it, in the frame view, and how that view is turned.
    Crop {
        crop: Crop,
        turn: ViewTurn,
    },
    /// As fitted, TL, TR, BR, BL normalised in the capture view.
    Corners {
        corners: [[f32; 2]; 4],
    },
    VariantCreated {
        variant: VariantId,
    },
    /// A library undo or redo restored or deleted this variant again.
    VariantRestored {
        scan: ScanId,
        variant: VariantId,
    },
    VariantDeleted {
        scan: ScanId,
        variant: VariantId,
    },
    /// What changing the scan's setup to it changes, or would (FR-LENS-02).
    SetupChanges {
        changes: Vec<SetupChange>,
    },
    /// Where the roll's pick moves (FR-VER-03), when what goes is the pick's and the roll stays.
    Removal {
        pick: Option<Pick>,
    },
    /// An undo or redo with nothing to undo or redo.
    Nothing,
    /// An undo or redo, stepped from `frame`, where the cursor goes: the frames it changed, by number.
    Stepped {
        frame: FrameId,
        frames: Vec<u32>,
        change: Change,
    },
    /// How many frames an action changed.
    Changed {
        frames: u32,
    },
    GpuFixtures {
        c41: GpuPatch,
        bw: GpuPatch,
    },
    Setup {
        setup: ScanSetup,
    },
    Recipe {
        recipe: Recipe,
    },
    ExportPreset {
        preset: ExportPreset,
    },
    Variant {
        variant: Box<VariantView>,
    },
    NamePreview {
        preview: NamePreview,
    },
    ExportPlan {
        plan: Box<ExportPlan>,
    },
    ExportStarted {
        job: JobId,
    },
    KeyMap {
        overrides: Vec<KeyOverride>,
    },
}

/// A RAW file in a folder to import, its metadata only (FR-IMP-02).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct RawGlance {
    pub name: String,
    /// The camera its metadata names, as "Nikon Z 6II".
    pub camera: Option<String>,
    /// EXIF `DateTimeOriginal`: when it was scanned.
    pub captured: Option<DateTime>,
    /// From its EXIF; `None` when that doesn't record the time.
    pub exposure: Option<Exposure>,
    /// Distance from an even frame (`halid_core::flatfield::unevenness`); `None` when unknown.
    pub unevenness: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
pub struct Neighbour {
    pub path: PathBuf,
    /// How many RAW files it holds.
    pub files: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FolderReading {
    pub path: PathBuf,
    /// How many RAW files it holds, and how many of them have been read.
    pub files: u32,
    pub read: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FolderListing {
    pub path: PathBuf,
    /// In frame order (FR-IMP-01), the flat-field included.
    pub files: Vec<String>,
    pub camera: Option<String>,
    pub captured: Option<CaptureWindow>,
    /// The scan date it suggests (FR-LIB-05): its first capture's day.
    pub scan_date: Option<Date>,
    /// A file that looks like a flat-field, offered as the scan's flat (FR-IMP-06).
    pub flat_field: Option<String>,
    /// When the scanning camera exposed the frames differently (FR-IMP-10); `None` when not.
    pub varied_exposure: Option<ExposureRange>,
    /// Read without changing anything (FR-IMP-09); none when it has none.
    pub settings: Option<FoundSettings>,
    /// The main one first; none when it has none, or when they can't be imported nor moved.
    pub answers: Vec<SettingsAnswer>,
    /// `<.halid>.<name>` beside its RAW files; none when they can't be set aside.
    pub set_aside_as: Option<String>,
    /// Its parent's folders that hold RAW files, its own among them, by name (FR-IMP-01).
    pub beside: Vec<Neighbour>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FolderSettings {
    /// `saved`: when its files were last written, in seconds since 1970 (UTC).
    Saved {
        scan: Box<ScanBrief>,
        #[cfg_attr(feature = "ts", ts(type = "number | null"))]
        saved: Option<u64>,
    },
    /// Saved state that can't be read (NFR-REL-02).
    Unreadable {
        problem: StateProblem,
    },
}

/// Set aside in a scan's folder by start over (FR-DATA-08), as `<.halid>.<name>`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct EarlierSettings {
    /// "previous", "previous-2", "damaged"…
    pub name: String,
    /// Every file of them, read without changing anything.
    pub settings: FolderSettings,
}

/// The core's reading of [`FolderSettings`] against the library (FR-IMP-09).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FoundSettings {
    /// Not in the library: kept, or set aside and the folder imported as new.
    Saved {
        scan: Box<ScanBrief>,
        #[cfg_attr(feature = "ts", ts(type = "number | null"))]
        saved: Option<u64>,
    },
    /// In the library: the one to work on, not imported again.
    InLibrary {
        roll: RollId,
        scan: ScanId,
    },
    /// Damaged with no good copy (NFR-REL-02): only set aside, as `.halid.damaged`.
    Damaged {
        problem: StateProblem,
    },
    /// Saved by a newer version, or unreadable: not the app's to import or move.
    Blocked {
        problem: StateProblem,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ImportSetup {
    /// The library's of that name, or a new one; none: the last used setup's.
    pub setup: Option<String>,
    pub flat: FlatChoice,
    /// The file "Choose another file…" picked, kept while another choice is made.
    pub flat_file: Option<PathBuf>,
    /// The film faced the camera emulsion side (FR-GEO-03); none: as the setup has it.
    pub mirrored: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum FlatChoice {
    /// The one it suggests ([`ImportView::suggested`]).
    #[default]
    Suggested,
    /// The file picked ([`ImportSetup::flat_file`]).
    File,
    None,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase", default)]
pub struct ImportPatch {
    /// Another setup: the film's side follows it again, unless `mirrored` says.
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setup: Option<String>,
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flat: Option<FlatChoice>,
    /// A file picked: it becomes the flat-field.
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flat_file: Option<PathBuf>,
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mirrored: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ImportView {
    pub chosen: ImportSetup,
    /// The one chosen, or the last used setup's; empty when the library has none yet.
    pub setup: String,
    /// When none is typed: "Nikon Z 6II setup" after the folder's camera, or "Scan setup".
    pub new_name: String,
    /// The setup as the scan will have it, flat and side chosen; none for a new setup's name.
    pub copy: Option<ScanSetup>,
    /// The folder's own, when one of its files looks like one (FR-IMP-02), or else the setup's.
    pub suggested: Option<SuggestedFlat>,
    pub flat: Option<PathBuf>,
    /// Whether its frames come out flipped back (FR-GEO-03), as chosen or as the setup's do.
    pub mirrored: bool,
    /// The folder's RAW files but the flat-field it uses, in frame order.
    pub frames: Vec<String>,
    /// Once the shell has checked it ([`Command::CheckImportFlat`]).
    pub check: Option<FlatReport>,
    /// What a new roll's format starts as (FR-LIB-04, -06): the last roll's, or 35mm for the library's first.
    pub format: Format,
    /// The roll it's from: the one added to the library last; none when it's the default.
    pub format_from: Option<RollId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FlatReport {
    /// Its peak as a share of full scale; its picture is served from now on (`fc://flat`).
    Checked {
        warnings: Vec<FlatWarning>,
        peak: f32,
        camera: Option<String>,
    },
    /// Why it can't be checked: it can't be read, say.
    Refused {
        error: CommandError,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct SuggestedFlat {
    pub path: PathBuf,
    pub from: FlatFrom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum FlatFrom {
    /// One of the folder's files looks like a flat-field.
    Folder,
    Setup,
}

/// What start over sets settings that read aside as, `<.halid>.previous`.
pub const ASIDE_PREVIOUS: &str = "previous";
/// What start over sets damaged settings aside as, `<.halid>.damaged` (NFR-REL-02).
pub const ASIDE_DAMAGED: &str = "damaged";

impl FoundSettings {
    pub fn set_aside_as(&self) -> Option<&'static str> {
        match self {
            FoundSettings::Saved { .. } => Some(ASIDE_PREVIOUS),
            FoundSettings::Damaged { .. } => Some(ASIDE_DAMAGED),
            FoundSettings::InLibrary { .. } | FoundSettings::Blocked { .. } => None,
        }
    }

    /// The answers they take (FR-IMP-09), the main one first.
    pub fn answers(&self) -> Vec<SettingsAnswer> {
        use SettingsAnswer::*;
        match self {
            FoundSettings::Saved { .. } => vec![Keep, StartOver],
            FoundSettings::InLibrary { .. } => vec![OpenRoll, NewVariant],
            FoundSettings::Damaged { .. } => vec![StartOver],
            FoundSettings::Blocked { .. } => Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum SettingsAnswer {
    Keep,
    StartOver,
    /// A library scan's: go to its roll page.
    OpenRoll,
    /// A library scan's: a new variant of it from auto.
    NewVariant,
}

/// Each setting's span across a folder's frames, the flat left out (FR-IMP-10).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
pub struct ExposureRange {
    /// Seconds.
    pub time: Span,
    pub aperture: Option<Span>,
    pub iso: Option<Span>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
pub struct Span {
    pub least: f32,
    pub most: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
pub struct CaptureWindow {
    pub first: DateTime,
    pub last: DateTime,
}

/// Why a command was refused; the UI words the message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CommandError {
    #[error("no such {what:?}: {id}")]
    NotFound {
        what: Thing,
        id: String,
    },
    /// The scan's folder is offline: frames can't be edited (FR-LIB-11).
    #[error("scan {scan} is offline")]
    Offline {
        scan: ScanId,
    },
    #[error("no scan is open")]
    NoOpenScan,
    /// C, M, Y and S do nothing on B&W (FR-LAB-13).
    #[error("{control:?} is inactive on B&W")]
    Inactive {
        control: LabControl,
    },
    #[error("a scan keeps at least one variant")]
    LastVariant,
    #[error("a name can't be empty")]
    EmptyName,
    #[error("a setup is already called {name}")]
    NameTaken {
        name: String,
    },
    #[error("the folder holds no RAW files")]
    EmptyFolder,
    #[error("{file}: {problem:?}")]
    Unreadable {
        file: String,
        problem: FileProblem,
    },
    #[error("{file:?} couldn't be written: {problem:?}")]
    NotWritten {
        file: PathBuf,
        problem: FileProblem,
    },
    #[error("the region has no pixels to sample")]
    EmptyRegion,
    #[error("scan {scan} is already in the library")]
    AlreadyInLibrary {
        scan: ScanId,
    },
    /// The folder was listed without them; nothing changed, and the UI asks (FR-IMP-09).
    #[error("the folder has settings the import didn't ask about")]
    SettingsFound,
    #[error("scan {scan} isn't loaded")]
    NotLoaded {
        scan: ScanId,
    },
    /// Out of its choices, or of the wrong kind.
    #[error("{control:?} doesn't take that value")]
    BadValue {
        control: Control,
    },
    /// Another scope's command changes it: preferences go through `set_preference`.
    #[error("{control:?} is a {scope:?} setting")]
    WrongScope {
        control: Control,
        scope: Scope,
    },
    /// A control that does nothing here: the B&W source on C-41.
    #[error("{control:?} does nothing here")]
    InactiveControl {
        control: Control,
    },
    /// Locking levels takes those of the frame's last render, and there's none yet.
    #[error("the frame hasn't rendered yet")]
    NotRendered,
    /// Accepted means seen (§5.3): these frames, by number, still show the camera's preview.
    #[error("frames {frames:?} are still converting")]
    Converting {
        frames: Vec<u32>,
    },
    #[error("the region is on the {on:?}, not the rebate")]
    NotOnRebate {
        on: Surface,
    },
    #[error("nothing is copied")]
    NothingCopied,
    /// The sample is taken through the roll's base and levels, not found yet (FR-LAB-18).
    #[error("scan {scan} isn't analysed yet")]
    NotAnalysed {
        scan: ScanId,
    },
    #[error("the frame's capture hasn't rendered yet")]
    NoCapture,
    /// "Locate…" chose another scan's folder, or RAW files that aren't this scan's.
    #[error("the folder holds a different scan")]
    NotThisScan {
        expected: Box<ScanBrief>,
        found: Box<ScanBrief>,
    },
    /// A scan to open, a folder to import or "Locate…"'s choice; nothing is written there.
    #[error("the saved state can't be read: {problem:?}")]
    UnreadableState {
        problem: StateProblem,
    },
    /// The core hasn't loaded its state either: its corrections would be lost.
    #[error("the folder has scan {scan}'s RAW files but not its saved state")]
    NoSavedState {
        scan: ScanId,
    },
    /// It reads, or can't for a reason starting over won't mend: a newer version, permissions.
    #[error("scan {scan}'s saved state isn't damaged")]
    NotDamaged {
        scan: ScanId,
    },
    #[error("the export can't start: {block:?}")]
    ExportBlocked {
        block: ExportBlock,
    },
    #[error("nothing to export")]
    NothingToExport,
    /// The search hasn't ended, or found nothing to add or relink.
    #[error("nothing found to add")]
    NothingFound,
}

/// A folder of RAW files without saved state has only its files' count.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ScanBrief {
    pub roll: Option<String>,
    pub scan: Option<ScanId>,
    pub files: u32,
    pub scanned: Option<Date>,
}

impl ScanBrief {
    pub fn of(file: &ScanFile) -> Self {
        Self {
            roll: Some(file.roll.name.clone()),
            scan: Some(file.scan.id.clone()),
            files: file.scan.frames.len() as u32,
            scanned: file.scan.scan_date,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum Thing {
    Roll,
    Scan,
    Variant,
    Frame,
    Setup,
    Recipe,
    ExportPreset,
    Job,
    EarlierSettings,
}

/// Every event an input produced, applied by the UI as one change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: u64,
    pub events: Vec<Event>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Suggestion {
    /// A second frame flipped by hand: the captures may be mirrored (FR-GEO-03).
    FlipScan {
        scan: ScanId,
    },
}

/// What opening a scan asks about: `SetScanSetup` takes it, `KeepScanSetup` keeps the copy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct NewerSetup {
    pub setup: String,
    pub name: String,
    pub changes: Vec<SetupChange>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SetupChange {
    /// Its captures are mirror images now, or no longer (FR-GEO-03).
    Mirrored {
        now: bool,
    },
    /// Another flat-field file, or none (FR-LENS-03).
    FlatField {
        now: Option<String>,
    },
    /// Another lens distortion (FR-LENS-05).
    Distortion,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Event {
    Library {
        rolls: Vec<RollEntry>,
        offline: Vec<ScanId>,
        unreadable: Vec<UnreadableScan>,
        custom_stocks: Vec<Stock>,
        setups: Vec<SetupView>,
        flats: Vec<FlatCheck>,
    },
    RollsChanged {
        rolls: Vec<RollEntry>,
    },
    RollsRemoved {
        rolls: Vec<RollId>,
    },
    ScanStatus {
        scan: ScanId,
        offline: bool,
    },
    /// `problem` none: it reads again (NFR-REL-02).
    ScanUnreadable {
        scan: ScanId,
        problem: Option<StateProblem>,
    },
    CustomStocks {
        stocks: Vec<Stock>,
    },
    /// The last used first.
    Setups {
        setups: Vec<SetupView>,
    },
    /// In the order they were made, and the one last used with each stock (FR-ADJ-06).
    Recipes {
        recipes: Vec<Recipe>,
        by_stock: BTreeMap<String, String>,
    },
    /// And whether the settings in use have changed since the chosen one (FR-EXP-08).
    ExportPresets {
        presets: Vec<ExportPreset>,
        changed: bool,
    },
    Flats {
        flats: Vec<FlatCheck>,
    },
    Preferences {
        preferences: Preferences,
        controls: Values,
    },
    /// By stage (FR-IMP-04); `done` once every frame is read, reported until every frame is through every stage.
    ImportProgress {
        scan: ScanId,
        total: u32,
        read: u32,
        detected: u32,
        rendered: u32,
        failed: Vec<String>,
        check: Vec<FrameId>,
        done: bool,
    },
    /// From when a folder is chosen until it's summed up or let go (none).
    FolderReading {
        reading: Option<FolderReading>,
    },
    /// It stays until another is, or the import lets it go (none).
    FolderListed {
        listing: Option<FolderListing>,
    },
    /// From `find_scans` until `close_find_scans` (none).
    FindScans {
        find: Option<FindView>,
    },
    Import {
        import: ImportView,
    },
    LibraryView {
        view: LibraryView,
    },
    ScanOpened {
        snapshot: Box<ScanSnapshot>,
    },
    ScanClosed,
    FramesChanged {
        frames: Vec<FrameView>,
    },
    VariantChanged {
        variant: VariantView,
    },
    /// [`Command::SetRollVariant`]'s; none while it can't be read (offline, say) or there's none.
    RollVariant {
        variant: Option<VariantView>,
    },
    FrameRendered {
        frame: FrameId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        stats: RenderStats,
        verdict: Verdict,
    },
    /// The change stays in memory, and the shell tries again with the next change (FR-DATA-03).
    SaveFailed {
        doc: DocRef,
        problem: SaveProblem,
    },
    /// The variant is back, as it still is in its folder.
    VariantNotDeleted {
        scan: ScanId,
        variant: VariantId,
        problem: SaveProblem,
    },
    /// `None` once the scan's state is in its folder again (FR-DATA-02).
    ScanKeptAt {
        scan: ScanId,
        at: Option<PathBuf>,
    },
    /// The last change before the damage may be missing (NFR-REL-02).
    Restored {
        files: Vec<PathBuf>,
    },
    /// Scans whose files changed elsewhere while they had changes to save (FR-DATA-09), oldest first: each is asked about.
    ChangedElsewhere {
        scans: Vec<ScanId>,
    },
    /// The open scan, read again: its files changed elsewhere, and it had nothing to save (FR-DATA-09).
    ScanReloaded {
        scan: ScanId,
    },
    /// Something to offer the user, once, as it becomes likely they want it.
    Suggested {
        suggestion: Suggestion,
    },
    /// The analysis after `frame` taught its run placed `frames` to check again (FR-GEO-11).
    Taught {
        frame: u32,
        frames: u32,
    },
    PreviewMode {
        mode: PreviewMode,
    },
    /// When a frame is copied, and when a paste chooses other groups (FR-ROLL-01, -02).
    Clipboard {
        copied: Box<Copied>,
    },
    KeyMap {
        overrides: Vec<KeyOverride>,
    },
    /// When the shell first checks a destination, and whenever a check finds it changed (FR-EXP-10).
    Destination {
        folder: PathBuf,
        writable: bool,
    },
    /// Every export job: running, waiting, then finished (FR-EXP-05).
    Exports {
        jobs: Vec<JobView>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Copied {
    pub frame: FrameId,
    /// Its frame number, from 1.
    pub index: u32,
    pub edit: FrameEdit,
    /// Straighten and rotate as its scan showed them (FR-GEO-03, -04).
    pub controls: Values,
    /// Its Lab steps as the user reads them (FR-LAB-05).
    pub steps: LabCorrection,
    /// What a plain paste takes: the last groups chosen, every group at first.
    pub groups: Vec<PasteGroup>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ScanSnapshot {
    pub roll: RollId,
    pub scan: Scan,
    pub variant: VariantView,
    /// In frame order.
    pub frames: Vec<FrameView>,
    pub frames_per_strip: u32,
    pub offline: bool,
    pub kept_at: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct VariantView {
    pub scan: ScanId,
    pub meta: VariantMeta,
    pub base: BaseSettings,
    pub levels: LevelsSettings,
    pub strip: StripState,
    pub controls: Values,
    pub problem: Option<AnalysisProblem>,
    /// Its copy of the recipe it uses (FR-ADJ-06), which the header names.
    pub recipe: Option<Recipe>,
    /// The scan's frames whose rebate clips in the RAW, as detection last found them (§4).
    pub base_clips: u32,
}

impl VariantView {
    pub fn of(
        scan: &ScanId,
        v: &Variant,
        problem: Option<AnalysisProblem>,
        base_clips: u32,
    ) -> Self {
        Self {
            scan: scan.clone(),
            meta: v.meta.clone(),
            base: v.base.clone(),
            levels: v.levels,
            strip: v.strip,
            controls: crate::controls::values(&v.look(), &()),
            problem,
            recipe: v.recipe.clone(),
            base_clips,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FrameView {
    pub id: FrameId,
    /// Frame number in file order, from 1.
    pub index: u32,
    pub file: String,
    pub edit: FrameEdit,
    /// `edit.lab` in the user's step convention (FR-LAB-05); the edit itself is in print density.
    pub steps: LabCorrection,
    /// Bumped on every change, so previews know when to update (§9.4).
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub rev: u64,
    pub can_undo: bool,
    pub can_redo: bool,
    pub stats: Option<RenderStats>,
    /// What its latest render's tone says, and the steps to try in the user's convention.
    pub verdict: Option<Verdict>,
    /// Where its overlays sit in the UI's views, once a render has said its capture's size.
    pub layout: Option<FrameLayout>,
    /// Its stage 5 density as a digest: GPU previews fetch it again when it changes (§9.4).
    pub density: String,
    pub controls: Values,
    /// Its RAW file is gone, nor found renamed: the frame keeps its settings (FR-DATA-07).
    pub missing: bool,
    pub problem: Option<FrameProblem>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FormatInfo {
    pub format: Format,
    pub frames_per_strip: u32,
    pub film_size: Option<FilmSize>,
    /// Width over height of a frame as it lies in a horizontal strip.
    pub aspect: Option<f32>,
    pub sprockets: bool,
}

impl FormatInfo {
    pub fn of(format: Format) -> Self {
        Self {
            format,
            frames_per_strip: format.frames_per_strip(),
            film_size: format.film_size(),
            aspect: format.aspect(),
            sprockets: format.has_sprockets(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DocRef {
    Library,
    CustomStocks,
    Setups,
    Recipes,
    ExportPresets,
    Preferences,
    KeyMap,
    Scan {
        scan: ScanId,
    },
    Variant {
        scan: ScanId,
        variant: VariantId,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Doc {
    /// `library.json` (FR-LIB-02).
    Library {
        file: LibraryFile,
    },
    /// The config directory's `stocks.json` (FR-LIB-03).
    CustomStocks {
        file: StocksFile,
    },
    /// The config directory's `setups.json` (FR-LENS-02).
    Setups {
        file: SetupsFile,
    },
    /// The config directory's `recipes.json` (FR-ADJ-06).
    Recipes {
        file: RecipesFile,
    },
    /// The config directory's `export-presets.json` (FR-EXP-08).
    ExportPresets {
        file: ExportPresetsFile,
    },
    /// The config directory's `preferences.json` (FR-DATA-06).
    Preferences {
        file: PreferencesFile,
    },
    /// The config directory's `keymap.json` (FR-KEY-06).
    KeyMap {
        file: KeyMapFile,
    },
    /// `<folder>/.halid/scan.json`.
    Scan {
        folder: PathBuf,
        file: Box<ScanFile>,
        /// The file as last read or written here: one changed since isn't written over (FR-DATA-09).
        base: Option<Stamp>,
    },
    /// `<folder>/.halid/variants/<id>.json`.
    Variant {
        folder: PathBuf,
        scan: ScanId,
        /// The scan's, which a folder with no saved state must hold the RAW files of (FR-LIB-11).
        frames: Vec<ScanFrame>,
        variant: Box<Variant>,
        base: Option<Stamp>,
    },
}

impl DocRef {
    /// The scan whose folder holds it.
    pub fn scan(&self) -> Option<&ScanId> {
        match self {
            DocRef::Scan { scan } | DocRef::Variant { scan, .. } => Some(scan),
            DocRef::Library
            | DocRef::CustomStocks
            | DocRef::Setups
            | DocRef::Recipes
            | DocRef::ExportPresets
            | DocRef::Preferences
            | DocRef::KeyMap => None,
        }
    }
}

impl Doc {
    pub fn key(&self) -> DocRef {
        match self {
            Doc::Library { .. } => DocRef::Library,
            Doc::CustomStocks { .. } => DocRef::CustomStocks,
            Doc::Setups { .. } => DocRef::Setups,
            Doc::Recipes { .. } => DocRef::Recipes,
            Doc::ExportPresets { .. } => DocRef::ExportPresets,
            Doc::Preferences { .. } => DocRef::Preferences,
            Doc::KeyMap { .. } => DocRef::KeyMap,
            Doc::Scan { file, .. } => DocRef::Scan {
                scan: file.scan.id.clone(),
            },
            Doc::Variant { scan, variant, .. } => DocRef::Variant {
                scan: scan.clone(),
                variant: variant.meta.id.clone(),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Effect {
    /// Debounced (FR-DATA-03); the content comes from the core when it's written (NFR-PERF-08).
    Write {
        doc: DocRef,
    },
    /// `files` none when the core never had them loaded: the shell looks.
    DropPreviews {
        scan: ScanId,
        folder: PathBuf,
        files: Vec<String>,
    },
    /// A variant's file (FR-VER-02); removing a roll or scan never deletes files (FR-LIB-02).
    DeleteVariant {
        folder: PathBuf,
        scan: ScanId,
        variant: VariantId,
    },
    /// [`Fact::ScanLoaded`] after the batch; `unreadable` is known already, so needn't be logged.
    ReadScan {
        scan: ScanId,
        folder: PathBuf,
        unreadable: Option<StateProblem>,
    },
    /// [`Fact::LookedFor`] at once, so a folder gone since is offline before the command.
    LookFor {
        folders: Vec<ScanToLoad>,
    },
    /// [`Fact::LookedAfter`], off the thread: a key on a scan kept on a share waits for no look (FR-LIB-11).
    LookAfter {
        scan: ScanId,
        folder: PathBuf,
    },
    /// [`Fact::DestinationChecked`] at once, creating nothing (FR-EXP-10); `names` are relative to `folder`.
    CheckDestination {
        folder: PathBuf,
        names: Vec<String>,
    },
    /// [`Fact::DestinationChecked`] for no names, off the thread: the Export tab waits for no test write on a share.
    CheckWritable {
        folder: PathBuf,
    },
    /// [`Fact::SavedAll`] after the batch that asked (FR-DATA-03).
    SaveAll,
    /// At start: thumbnails of scans not in `scans` go (§9.4).
    KeepThumbs {
        scans: Vec<ScanId>,
    },
    /// [`Fact::Analysed`]; once a newer one is asked for, the shell may stop this one.
    Analyse {
        scan: ScanId,
        variant: VariantId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        source: Source,
        look: VariantLook,
        frames: Vec<AnalyseFrame>,
        /// For the roll levels when the roll's own axis is unclear (FR-LVL-07).
        stock_axis: Option<StockAxis>,
    },
    /// [`Fact::Rendered`] for each frame, at its revision (§9.4).
    Render {
        scan: ScanId,
        variant: VariantId,
        source: Source,
        look: VariantLook,
        lab: LabConfig,
        frames: Vec<RenderFrame>,
    },
    /// For embedded previews, which need no flat-field, so they don't wait for one (FR-IMP-03).
    FrameFiles {
        scan: ScanId,
        folder: PathBuf,
        frames: Vec<ScanFrame>,
    },
    /// [`Fact::FlatsChecked`], first as soon as it knows which are there: renders wait for that.
    CheckFlats {
        flats: Vec<PathBuf>,
    },
    /// [`Fact::FlatsFound`] after the batch, for those not where their setups say: the first place each is.
    FindFlats {
        flats: Vec<FlatGuess>,
    },
    /// [`Fact::ImportFlatChecked`]; its picture is kept for the setup step (`fc://flat`, §9.4).
    CheckImportFlat {
        flat: PathBuf,
        folder: PathBuf,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
    },
    /// [`Fact::FolderProgress`], then [`Fact::FolderRead`]; a newer read supersedes it.
    ReadFolder {
        path: PathBuf,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        files: Vec<String>,
    },
    /// A new import let the folder go.
    StopReadingFolder,
    /// [`Fact::FlatChecked`] at once; against a folder's first frame: camera, size, orientation.
    CheckFlat {
        flat: PathBuf,
        folder: Option<PathBuf>,
    },
    /// [`Fact::KeyMapWritten`] at once.
    WriteKeyMap {
        path: PathBuf,
        overrides: Vec<KeyOverride>,
    },
    /// [`Fact::KeyMapRead`] at once.
    ReadKeyMap {
        path: PathBuf,
    },
    /// [`Fact::NeutralSampled`] or [`Fact::SampleFailed`] at once (FR-LAB-18).
    SampleNeutral {
        job: Box<SampleJob>,
        region: Crop,
        apply: bool,
    },
    /// [`Fact::BaseSampled`] or [`Fact::SampleFailed`] at once (FR-CONV-03).
    SampleBase {
        job: Box<SampleJob>,
        region: Crop,
        apply: bool,
    },
    /// [`Fact::Relink`] at once, then [`Fact::Restored`] for files back from their `.bak`.
    ReadRelink {
        scan: ScanId,
        chosen: PathBuf,
        others: Vec<ScanToLoad>,
    },
    /// [`Fact::FindProgress`], then [`Fact::ScansFound`], off the thread, writing nothing; a newer one supersedes it.
    FindScans {
        root: PathBuf,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
    },
    /// The search under way stops, and reports nothing more.
    StopFindingScans,
    /// [`Fact::FoundRead`], off the thread.
    ReadFound {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        folders: Vec<PathBuf>,
    },
    /// [`Fact::FoldersChecked`], off the thread: a share that doesn't answer waits its timeout.
    CheckFolders {
        folders: Vec<FolderToCheck>,
    },
    /// [`Fact::SavedChecked`] off the thread, once the scan's changes waiting to be saved are (FR-DATA-09).
    CheckSaved {
        scan: ScanId,
        folder: PathBuf,
        rev: u64,
    },
    /// What the shell couldn't save while their folders were gone.
    SaveAgain {
        scans: Vec<ScanId>,
    },
    /// The shell reports [`Fact::FolderFound`] at once: none when it can't be listed.
    ListFolder {
        path: PathBuf,
    },
    /// [`Fact::EarlierPeeked`] at once, nothing changed (FR-DATA-08).
    PeekEarlier {
        scan: ScanId,
        folder: PathBuf,
        name: String,
    },
    /// [`Fact::BroughtBack`] or [`Fact::NotBroughtBack`] after the batch (FR-DATA-08).
    BringBack {
        scan: ScanId,
        folder: PathBuf,
        name: String,
    },
    /// Undo a bring back the core couldn't take: `own` back in place, `name` aside again.
    SwapBack {
        folder: PathBuf,
        own: Option<String>,
        name: String,
    },
    /// [`Fact::Import`] at once, then [`Fact::KeptAt`] and [`Fact::Restored`].
    ReadImport {
        path: PathBuf,
        target: ImportTarget,
        setup: Option<SetupDraft>,
        recipe: Option<String>,
        scan_date: Option<Date>,
        settings: Option<SettingsChoice>,
        upside_down: bool,
    },
    /// [`Fact::StartingOver`] at once (NFR-REL-02).
    StartOver {
        scan: ScanId,
        folder: PathBuf,
    },
    /// [`Fact::CameraRead`] at once.
    ReadCamera {
        raw: PathBuf,
    },
    /// [`Fact::EarlierRead`] at once, nothing changed (FR-DATA-08).
    ReadEarlier {
        folder: PathBuf,
    },
    /// [`Fact::SetAside`] at once; nothing deleted, and if one can't move, those moved go back.
    SetAside {
        folder: PathBuf,
        name: String,
    },
    /// The shell serves its thumbnails (`listed`, §9.4) before the UI hears of the listing.
    ShowFolder {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
    },
    /// [`Fact::ExportFrameStarted`] and [`Fact::ExportFrameEnded`] for each frame (§9.5).
    Export {
        job: Box<ExportJob>,
    },
    /// The shell stops the frames being written and reports how each frame ended, those it never started as cancelled.
    CancelExport {
        job: JobId,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub folder: PathBuf,
    pub flat: Option<PathBuf>,
    /// The setup's k1 and mirror, and the roll's format, for stage 3.
    pub optics: ScanOptics,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct AnalyseFrame {
    pub frame: FrameId,
    pub file: String,
    /// Where it lies on its capture: the roll's statistics don't follow framing (FR-LVL-05).
    pub geometry: Geometry,
    /// Skipped frames are left out of the base and the roll levels (FR-LAB-08).
    pub skipped: bool,
    /// A frame nobody else has decided the skip of, with the preference on (FR-LAB-19).
    pub find_blank: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FoundBlank {
    pub frame: FrameId,
    /// `None`: not blank.
    pub blank: Option<Blank>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct RenderFrame {
    pub frame: FrameId,
    /// Frame number in file order, from 1.
    pub index: u32,
    pub file: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub rev: u64,
    pub edit: FrameEdit,
    /// Its rendered look's digest: what names its cached thumbnail.
    pub look: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub response: Response,
    pub batch: Batch,
    pub effects: Vec<Effect>,
}

/// A contract enum's value by its name in the contract.
pub(crate) fn contract_name(value: impl Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_tells_left_out_from_cleared() {
        let p: RollPatch = serde_json::from_str(r#"{"notes": "x"}"#).unwrap();
        assert_eq!(
            (p.stock, p.seq, p.notes.as_deref()),
            (None, None, Some("x"))
        );
        let p: RollPatch = serde_json::from_str(r#"{"stock": null, "seq": null}"#).unwrap();
        assert_eq!((p.stock, p.seq), (Some(None), Some(None)), "null clears");
        let p: RollPatch = serde_json::from_str(r#"{"seq": 2}"#).unwrap();
        assert_eq!(p.seq, Some(Some(2)));
        assert_eq!(
            serde_json::to_string(&RollPatch {
                seq: Some(None),
                ..Default::default()
            })
            .unwrap(),
            r#"{"seq":null}"#
        );
    }

    #[test]
    fn commands_have_a_stable_shape() {
        let c = Command::ApplyAction {
            frame: FrameId::for_index(12),
            action: Action::Step {
                control: LabControl::D,
                direction: Direction::Increase,
                coarse: true,
                run: None,
            },
            moves_to: None,
        };
        let json = serde_json::to_string(&Input::Command(c.clone())).unwrap();
        assert_eq!(
            json,
            r#"{"kind":"command","input":{"type":"applyAction","frame":"f012","action":{"type":"step","control":"d","direction":"increase","coarse":true}}}"#
        );
        assert_eq!(
            serde_json::from_str::<Input>(&json).unwrap(),
            Input::Command(c)
        );
    }
}
