//! The contract between the UI and the backend (SPEC §9.3): the commands the
//! UI sends, the replies and errors it gets back, and the events that carry
//! every change of state to it. The TypeScript types in
//! `ui/src/backend/contract.gen.ts` are generated from these.
//!
//! * A command returns a [`Response`]: the sequence number of the change it
//!   made, and a [`Reply`] or a [`CommandError`].
//! * State reaches the UI only as [`Batch`]es of [`Event`]s, one batch per
//!   input, in order. A command's `await` resolves once the UI has applied
//!   the batch with its sequence number.
//! * [`Effect`]s are the side effects the shell carries out: saving
//!   documents, analysing and rendering frames.

use std::collections::BTreeMap;
use std::path::PathBuf;

pub use halid_core::blank::Blank;
pub use halid_core::detect::Surface;
use halid_core::edges::{CornersFit, CornersHold, Edges};
use halid_core::geometry::{Corners, Crop, CropHold, FrameLayout, ScanOptics, ViewTurn};
use halid_core::levels::Levels;
use halid_core::model::{
    BaseSettings, CatalogStock, Date, DateTime, ExportPreset, ExportPresetsFile, FilmSize, Format,
    FrameEdit, FrameId, KeyMapFile, KeyOverride, LevelsSettings, LibraryFile, Pick, Preferences,
    PreferencesFile, Process, Recipe, RecipesFile, RollEntry, RollId, RollMeta, Scan, ScanFile,
    ScanFrame, ScanId, ScanSetup, SetupsFile, ShotDates, Stock, StocksFile, StripState, Variant,
    VariantId, VariantLook, VariantMeta,
};
pub use halid_core::model::{Exposure, RawFile, RawIdentity};
use halid_core::{FlatWarning, Geometry, LabConfig, LabControl, LabCorrection};
use serde::{Deserialize, Serialize};

use crate::controls::{Control, ControlSpec, Op, PasteGroup, Scope, Values};
use crate::export::{ExportBlock, ExportOffer, ExportPlan, ExportScope};
use crate::jobs::{ExportJob, FrameOutcome, JobId, JobView};
use crate::query::{LibraryQuery, LibraryView};
use crate::suggest::NameField;
use crate::template::{NamePreview, TokenSpec};

#[cfg(feature = "ts")]
use ts_rs::TS;

/// What the UI asks for, the core's commands (SPEC §9.3). One that needs
/// file I/O or a frame's pixels asks the shell for it with an effect, and
/// replies with its answer to the shell's ([`Reply::Pending`]). So does one
/// that needs something first: the folders it may touch looked for
/// ([`Effect::LookFor`]), then the scans it needs read, an export's
/// destination checked, or what was still to save saved. The core holds
/// it until the shell has answered, then runs it.
// One per user action, and boxed on its way to the engine thread; the size
// of ImportScan doesn't matter.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Command {
    /// The whole state again, as one batch: at start-up, or to resync after
    /// a missed batch.
    Snapshot,
    /// The film formats, the stock catalog, the controls and the file name
    /// template's tokens (FR-LIB-03, FR-LIB-04, FR-EXP-04).
    GetCatalog,
    /// Check a flat-field frame (FR-LENS-03): its exposure, and against a
    /// folder's frames when there is one ([`Effect::CheckFlat`]). The reply
    /// is [`Reply::FlatChecked`].
    CheckFlat {
        flat: PathBuf,
        folder: Option<PathBuf>,
    },
    /// Write the user's key map changes to a file the user chose
    /// (FR-KEY-06, [`Effect::WriteKeyMap`]).
    ExportKeyMap {
        path: PathBuf,
    },
    /// Read a key map from a file the user chose ([`Effect::ReadKeyMap`]);
    /// nothing changes. The reply is [`Reply::KeyMap`]: the UI takes what it
    /// can (`SetKeyMap`).
    ReadKeyMap {
        path: PathBuf,
    },
    /// The open scan's camera, as its first frame's metadata names it
    /// ([`Effect::ReadCamera`]): for Copy diagnostics (FR-HELP-05). The
    /// reply is [`Reply::ScanCamera`].
    ScanCamera,
    /// Import a folder as a new roll or a new scan of an existing roll
    /// (FR-IMP-01, FR-VER-01), with its scan setup (FR-IMP-06). The shell
    /// lists the folder and reads any state it carries
    /// ([`Effect::ReadImport`]), and passes the import on as
    /// [`Fact::Import`]; the core leaves the setup's
    /// flat-field out of the frames. `recipe` is the name of the one its
    /// first variant starts with (FR-ADJ-06). `settings` is what to do with
    /// the settings the folder already has, as the person chose
    /// (FR-IMP-09). With [`SettingsChoice::StartOver`], the shell reads
    /// them without changing anything ([`FolderImport::aside`]), and the
    /// core decides whether they may be set aside, and as what: they're set
    /// aside first, nothing deleted ([`Effect::SetAside`]), then the folder
    /// is imported as new. Without an answer, a folder that has settings is
    /// refused ([`CommandError::SettingsFound`]), and nothing changes.
    ImportScan {
        path: PathBuf,
        target: ImportTarget,
        setup: Option<SetupDraft>,
        recipe: Option<String>,
        scan_date: Option<Date>,
        settings: Option<SettingsChoice>,
    },
    /// Bring back the scan's earlier settings of `name` (FR-DATA-08). The
    /// shell reads them ([`Effect::PeekEarlier`]), and once the core says
    /// they may come back, what the scan has still to save is saved, its
    /// settings are set aside in their place, nothing deleted, and the
    /// shell reads the folder again ([`Effect::BringBack`]). The reply is
    /// [`Reply::BroughtBack`].
    BringBack {
        scan: ScanId,
        name: String,
    },
    /// "Locate…" (FR-LIB-11): `scan`'s folder is now `path`. The shell reads
    /// that folder, and those the other offline scans would be at if they
    /// moved with it ([`Effect::ReadRelink`]): the core decides.
    RelinkScan {
        scan: ScanId,
        path: PathBuf,
    },
    /// Look for every scan's folder again (FR-LIB-11): when the window gets
    /// focus. Replies at once: the shell looks off its thread, and says
    /// later which are there, and the RAW files in those of the scans the
    /// core has read ([`Effect::CheckFolders`]); the core decides which go
    /// offline, which come back, which it reads again ([`Effect::ReadScan`]),
    /// and which RAW files were renamed or have gone since (FR-DATA-07).
    CheckScans,
    /// List a folder before importing it (FR-IMP-01, -02): the shell finds
    /// its RAW files ([`Effect::ListFolder`]), and the core has them read in
    /// the background ([`Effect::ReadFolder`]), saying how far it has got
    /// ([`Event::FolderReading`]), then sums the folder up
    /// ([`Event::FolderListed`]). One without RAW files is refused at once.
    ScanFolder {
        path: PathBuf,
    },
    /// Start over a scan whose saved state is damaged with no good copy
    /// (NFR-REL-02). The shell lists the folder's RAW files
    /// ([`Effect::StartOver`]); the core says whether the scan can start
    /// over, has its state set aside, nothing deleted
    /// ([`Effect::SetAside`]), and makes the scan anew, in its roll.
    StartOver {
        scan: ScanId,
    },
    /// The earlier settings in a library scan's folder, set aside by start
    /// over (FR-DATA-08), each read without changing anything
    /// ([`Effect::ReadEarlier`]). The reply is [`Reply::EarlierSettings`].
    EarlierSettings {
        scan: ScanId,
    },
    /// Pick neutral (FR-LAB-18) on a region of a frame, normalised in its
    /// final view. The shell samples it ([`Effect::SampleNeutral`]); the
    /// reply is the core's to the sample. Without `apply`, nothing
    /// changes: the reply says what the steps would be.
    PickNeutral {
        frame: FrameId,
        region: Crop,
        apply: bool,
    },
    /// The base eyedropper (FR-CONV-03) on a region of a frame's capture,
    /// normalised. The shell samples it ([`Effect::SampleBase`]); the reply
    /// is the core's to the sample. Without `apply`, nothing changes: the
    /// reply says what the region lies on.
    SampleBase {
        frame: FrameId,
        region: Crop,
        apply: bool,
    },
    /// Filter, sort and search the library (FR-LIB-09, -10). The result
    /// arrives as [`Event::LibraryView`], and again whenever the library
    /// changes.
    SetLibraryQuery {
        query: LibraryQuery,
    },
    /// The default name for a new roll (FR-LIB-06), with the same-day suffix
    /// and order.
    SuggestRollName {
        stock: Option<Stock>,
        shot: ShotDates,
    },
    /// What a roll's film camera or lens field offers for what's typed
    /// (FR-LIB-06, [`crate::suggest`]): the names on the library's rolls,
    /// `roll`, the one being edited, left out. The reply is
    /// [`Reply::Suggestions`].
    SuggestNames {
        field: NameField,
        typed: String,
        roll: Option<RollId>,
    },
    UpdateRollMeta {
        roll: RollId,
        patch: RollPatch,
    },
    /// Save a custom stock for reuse (FR-LIB-03). The core gives it its ID,
    /// from the name; the reply is the stock, to set on a roll.
    AddCustomStock {
        name: String,
        process: Process,
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        iso: Option<u32>,
    },
    /// The user's preferences, all of them (FR-DATA-06): step sizes, the
    /// step convention and the key preset.
    SetPreferences {
        preferences: Preferences,
    },
    /// One preference changed with its control (the Preferences sheet): set,
    /// nudged or reset, as its declaration allows.
    SetPreference {
        control: Control,
        op: Op,
    },
    /// The user's key map changes, all of them (FR-KEY-06): kept and saved
    /// as they are; what they mean is the UI's.
    SetKeyMap {
        overrides: Vec<KeyOverride>,
    },
    /// The scan-setup library (FR-LENS-02): a new setup, its fields, its
    /// flat-field (checked first), and deleting it. Scans keep their own
    /// copies, so none of these changes a scan.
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
    /// "Change setup…": copy a setup into a scan, and render every variant
    /// of it again. A frame flipped by hand looks as it did when the mirror
    /// changes (FR-GEO-03). The reply is [`Reply::SetupChanges`]; without
    /// `apply`, nothing changes.
    SetScanSetup {
        scan: ScanId,
        setup: String,
        apply: bool,
    },
    /// The scan keeps its copy of its setup over the setup as edited since
    /// ([`NewerSetup`]): it isn't asked again until the next edit.
    KeepScanSetup {
        scan: ScanId,
    },
    /// The recipe library (FR-ADJ-06): a new recipe (its name made unique),
    /// its name or steps, and deleting it, each by its name. Variants keep
    /// their own copies, so none of these changes a variant.
    CreateRecipe {
        name: String,
        steps: LabCorrection,
    },
    UpdateRecipe {
        recipe: String,
        patch: RecipePatch,
    },
    DeleteRecipe {
        recipe: String,
    },
    /// A copy of a recipe into a variant, or none: a change to the whole
    /// variant, undone as its own settings are (§5.3). Every frame renders
    /// again and keeps its state. It becomes the recipe last used with the
    /// roll's stock. The reply is [`Reply::Variant`].
    SetVariantRecipe {
        scan: ScanId,
        variant: VariantId,
        recipe: Option<String>,
    },
    /// The export presets (FR-EXP-08), each by its name: a new one from the
    /// settings in use (its name made unique), which it becomes the chosen
    /// one of; a new name; the settings in use saved into one; and deleting
    /// one. None of these changes the settings in use.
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
    /// Choose a preset: every export setting becomes its. `None` chooses
    /// none, and leaves the settings as they are.
    ChooseExportPreset {
        preset: Option<String>,
    },
    /// "Locate…": where a scan's missing flat-field file is now. The scan's
    /// copy of its setup points to it, and the scan renders with it again.
    RelinkFlat {
        scan: ScanId,
        flat: PathBuf,
    },
    /// A new variant: a duplicate of another, or from auto (FR-VER-02).
    CreateVariant {
        scan: ScanId,
        from: VariantSource,
        name: Option<String>,
    },
    /// A variant's own settings, open or not: what the roll page's
    /// Conversion section shows (FR-LIB-13). The reply is [`Reply::Variant`].
    GetVariant {
        scan: ScanId,
        variant: VariantId,
    },
    /// Change a variant's own setting from the roll page; the reply is the
    /// variant as it is then.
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
    /// Delete a variant (not a scan's last one). Undone by
    /// [`Command::LibraryUndo`]. The reply is [`Reply::Removal`]; without
    /// `apply`, nothing changes and it says what deleting would do.
    DeleteVariant {
        scan: ScanId,
        variant: VariantId,
        apply: bool,
    },
    SetPick {
        roll: RollId,
        pick: Pick,
    },
    /// Remove a roll or a scan from the library. Files are never deleted
    /// (FR-LIB-02). The reply is [`Reply::Removal`]; without `apply`,
    /// nothing changes and it says what removing would do.
    RemoveFromLibrary {
        target: RemoveTarget,
        apply: bool,
    },
    /// Undo or redo the last deleted variant (the roll page's Ctrl Z).
    LibraryUndo,
    LibraryRedo,
    /// A new import lets the last one's folder go (FR-IMP-01): a folder
    /// being read stops, and none is listed. Leaving the import doesn't, so
    /// a folder being read is there to come back to. Its scan setup starts
    /// again from the last used setup's ([`ImportSetup`]).
    CloseFolder,
    /// The import's scan setup as its setup step changes it (FR-IMP-06):
    /// what [`Event::Import`] shows follows.
    ChangeImport {
        patch: ImportPatch,
    },
    /// Check the import's flat-field against its folder (FR-LENS-03), as
    /// its setup step shows it: [`ImportView::check`] has the shell's
    /// answer once it's in. A flat-field checked against the folder before
    /// isn't checked again.
    CheckImportFlat,
    /// Open a scan's variant in Review and Edit. A full snapshot arrives as
    /// [`Event::ScanOpened`]; the reply is [`Reply::Opened`].
    OpenScan {
        scan: ScanId,
        variant: VariantId,
    },
    CloseScan,
    /// A Lab-mode action on a frame of the open scan (§5.3).
    ApplyAction {
        frame: FrameId,
        action: Action,
    },
    /// Keep a frame's settings to paste (FR-ROLL-01), for the session.
    CopySettings {
        frame: FrameId,
    },
    /// Paste the kept settings onto frames of the open variant (FR-ROLL-02):
    /// the groups given, or the last ones (every group at first). The crop
    /// and the corners are never pasted. One change, undone on all of them.
    Paste {
        frames: Vec<FrameId>,
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        groups: Option<Vec<PasteGroup>>,
    },
    /// A frame's settings onto other frames (FR-ROLL-03's Sync selection):
    /// as a paste takes them, the groups given or the last ones, but from
    /// that frame, the clipboard left as it is. One change, undone on all.
    Sync {
        from: FrameId,
        frames: Vec<FrameId>,
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        groups: Option<Vec<PasteGroup>>,
    },
    /// A frame's crop and rotation, its straighten, quarter turns and flip,
    /// onto other frames (FR-GEO-08): the selection, or every frame. The
    /// crop goes as it's kept, a share of the straightened frame, so it
    /// lands on each frame's own picture; each keeps its own corners. One
    /// change, undone on all.
    ApplyGeometry {
        from: FrameId,
        frames: Vec<FrameId>,
    },
    /// Crop mode's draft (FR-GEO-02): a crop drawn in a frame's frame view,
    /// at the format's aspect inside the picture, holding what the hand did:
    /// a moved box keeps its size, a dragged edge or corner the opposite one.
    /// Without a crop, the largest, which resetting gives. `drawn_in` is the
    /// view's turn when the box was drawn, if it has turned since (the
    /// reply is in the view as it is). Nothing changes.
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
    /// The corners mode's draft (FR-GEO-09): a frame's corners moved by
    /// hand, TL, TR, BR, BL normalised in the capture view, fitted to the
    /// edges detection found on its capture as `how` says, holding the
    /// corner or side the hand moved. Nothing changes.
    FitCorners {
        frame: FrameId,
        corners: [[f32; 2]; 4],
        hold: CornersHold,
        how: CornersFit,
    },
    /// Put frames of the open variant back on the corners detection found
    /// ("Detect frame again", FR-GEO-01): corners placed by hand go. One
    /// change, undone on all of them.
    DetectAgain {
        frames: Vec<FrameId>,
    },
    /// "Flip the whole scan" (FR-GEO-03), from Edit's frame: the open
    /// scan's captures mirrored the other way. The frames flipped by hand
    /// keep how they look and the rest flip, in every variant: one change,
    /// undone on all. The library's setup the scan was made with takes the
    /// side too, for the next import.
    FlipScan {
        frame: FrameId,
    },
    /// Undo or redo the last change to a frame (FR-LAB-11). A change made to
    /// several frames at once is undone on all of them. With `run`, only the
    /// change that run made, and nothing when another is the last: how one
    /// of Edit's modes undoes its own steps and none made outside it.
    Undo {
        frame: FrameId,
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        run: Option<RunId>,
    },
    Redo {
        frame: FrameId,
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        run: Option<RunId>,
    },
    /// The frame the UI shows as active, saved so reopening returns to it
    /// (FR-DATA-04). The UI owns the cursor; this only writes it through.
    SetActiveFrame {
        frame: FrameId,
    },
    /// A frame of the open scan, named by the export settings' template:
    /// each token's value and the name, or what's wrong with the template
    /// (FR-EXP-04; the Export tab's token list and result).
    NamePreview {
        frame: FrameId,
    },
    /// What exporting a variant's whole roll, or some of its frames, would
    /// do (§6.9): the export guard's offers (FR-LAB-12), the destination
    /// and the file names, or what stops it. It changes nothing; the scan
    /// is read first when it isn't loaded (the library's `Ctrl+E` on a
    /// roll's pick).
    PlanExport {
        scan: ScanId,
        variant: VariantId,
        scope: ExportScope,
    },
    /// Export a variant's frames as an offer of its plan says (FR-EXP-05):
    /// the plan is made again, and the job takes everything it needs now,
    /// so a later change never alters it. It waits its turn in the queue.
    Export {
        scan: ScanId,
        variant: VariantId,
        offer: ExportOffer,
    },
    /// Cancel an export: a waiting one is dropped, the running one stops
    /// after the frames being written. The frames written stay.
    CancelJob {
        job: JobId,
    },
    /// Cancel every export, before quitting.
    CancelAll,
    /// Finished exports leave the queue.
    ClearJobs,
    /// The GPU self-test's patches (FR-VIEW-05, §9.4), C-41 and B&W, as the
    /// renderer takes them.
    GpuFixtures,
    /// What the UI found out about the GPU; the preview mode follows.
    ReportGpu {
        report: GpuReport,
    },
}

/// A scan setup's fields to change; those left out stay. An empty lens, or
/// a magnification of 0, is none.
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

/// A recipe's fields to change; those left out stay.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct RecipePatch {
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<LabCorrection>,
}

/// A setup in the library, with how it has been used.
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
    /// The newest scan's folder: what a new flat-field is checked against.
    pub folder: Option<PathBuf>,
}

/// A flat-field file as the shell found it (FR-LENS-03).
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
    Warned { warnings: Vec<FlatWarning> },
    /// Not there, or not readable: scans render without it.
    Missing,
}

/// A scan's folder to look for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FolderToCheck {
    pub scan: ScanId,
    pub folder: PathBuf,
    /// A scan the core has read: its frames, which the RAW files in its
    /// folder are matched to. None for one it hasn't.
    pub frames: Option<Vec<ScanFrame>>,
}

/// A frame of the open scan to sample, with what renders it.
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

/// Why a sample couldn't be taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SampleProblem {
    /// The roll's film base or levels aren't known yet: its analysis is
    /// still running (FR-IMP-04).
    NotAnalysed,
    Unreadable {
        problem: FileProblem,
    },
    /// The region holds no pixels to sample.
    EmptyRegion,
}

/// A scan's flat-field file as its setup names it, and where it would be
/// beside the scan's RAW files, by the same name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FlatBeside {
    pub scan: ScanId,
    pub flat: PathBuf,
    pub beside: PathBuf,
}

/// A flat-field file and its state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FlatCheck {
    pub flat: PathBuf,
    pub state: FlatState,
}

/// What the UI found out about the GPU (FR-VIEW-05, §9.4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GpuReport {
    /// No WebGL2, or no renderer could be made on it.
    Unavailable { reason: String },
    /// The self-test: the renderer's read-back pixels of the
    /// [`Command::GpuFixtures`] patches, 8-bit RGBA with the rows top first;
    /// the GPU's name, and how long it takes to draw a detail-size frame.
    SelfTest {
        renderer: String,
        ms: f32,
        c41: Vec<u8>,
        bw: Vec<u8>,
    },
    /// The renderer's context was lost.
    Lost,
}

/// The GPU as the core knows it (FR-VIEW-05).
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
    /// The self-test ran: how close the renderer came to the CPU, in
    /// ΔE2000, and whether that is within §12's limits.
    Tested {
        renderer: String,
        ms: f32,
        mean: f32,
        max: f32,
        passed: bool,
    },
    /// The context was lost since.
    Lost,
}

/// Where previews render (FR-VIEW-05): Edit's frame on the GPU, or JPEGs
/// from the CPU.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct PreviewMode {
    pub gpu: bool,
    /// On the CPU though the setting asks for the GPU (Auto or GPU): the
    /// header says CPU PREVIEW.
    pub fallback: bool,
    pub status: GpuStatus,
}

/// A GPU self-test patch: its density and its look, in the renderer's
/// formats (`halid_core::gpu`).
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
    /// The recipes, and the one last used with each stock (FR-ADJ-06).
    pub recipes: Vec<Recipe>,
    pub recipe_by_stock: BTreeMap<String, String>,
    /// The export presets (FR-EXP-08).
    pub export_presets: Vec<ExportPreset>,
    pub preferences: Preferences,
    /// The user's key map changes (FR-KEY-06).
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
    /// The shell has started, the library read: the core asks for what
    /// start-up does ([`Effect::KeepThumbs`], [`Effect::CheckFolders`]).
    Started,
    /// A scan's files, read from its folder ([`Effect::ReadScan`]), the RAW
    /// files in it now, which its frames are matched to (FR-DATA-07), and
    /// where its state is kept when its folder can't take it (FR-DATA-02).
    ScanLoaded {
        scan: ScanId,
        file: Box<ScanFile>,
        variants: Vec<Variant>,
        files: Vec<RawFile>,
        kept_at: Option<PathBuf>,
    },
    /// A scan's folder is missing (FR-LIB-11).
    ScanUnavailable { scan: ScanId },
    /// The folders looked for ([`Effect::LookFor`]): the scans whose
    /// folders are gone.
    LookedFor { gone: Vec<ScanId> },
    /// Which scans' folders are there, looked for
    /// ([`Effect::CheckFolders`]): the core decides what follows.
    FoldersChecked { folders: Vec<FolderCheck> },
    /// A scan's folder is there, but its saved state can't be read: the
    /// scan doesn't open, and nothing is written there (NFR-REL-02).
    ScanUnreadable { scan: ScanId, problem: StateProblem },
    /// "Locate…": the folder chosen for `scan`, and the folders the other
    /// offline scans would be at if they moved with it.
    Relink {
        scan: ScanId,
        chosen: Box<FoundFolder>,
        others: Vec<FoundScan>,
    },
    /// A folder to import, as the shell found it ([`Effect::ListFolder`]):
    /// its RAW files by name, the settings it already has, and `beside`, its
    /// parent's folders, its own among them, each with how many RAW files it
    /// holds (none when it has no parent). The core has the files read next
    /// ([`Effect::ReadFolder`]).
    FolderFound {
        path: PathBuf,
        files: Vec<String>,
        settings: Option<FolderSettings>,
        beside: Vec<Neighbour>,
    },
    /// `read` of the files of the folder being read at revision `rev`
    /// ([`Effect::ReadFolder`]) have been read.
    FolderProgress {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        read: u32,
    },
    /// Every RAW file of the folder read at revision `rev`, at a glance, in
    /// any order. The core sums the folder up as a [`FolderListing`].
    FolderRead {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        files: Vec<RawGlance>,
    },
    /// A folder to import, read by the shell ([`Effect::ReadImport`]).
    Import(Box<FolderImport>),
    /// A frame was rendered at this revision (§9.4), from a capture of this
    /// full-resolution size.
    Rendered {
        scan: ScanId,
        variant: VariantId,
        frame: FrameId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        stats: RenderStats,
        capture: [u32; 2],
    },
    /// Saving a document failed (a full disk, a folder that went away).
    SaveFailed { doc: DocRef, problem: SaveProblem },
    /// A deleted variant's file couldn't be deleted (a read-only folder, a
    /// folder that went away): it's still there, and would come back.
    VariantNotDeleted {
        scan: ScanId,
        variant: VariantId,
        problem: SaveProblem,
    },
    /// Where a scan's state is kept when its folder can't take it
    /// (FR-DATA-02): the data directory's fallback, or `None` once it is in
    /// the folder again. The shell says where it saved a scan's state each
    /// time it does.
    KeptAt { scan: ScanId, at: Option<PathBuf> },
    /// Everything still to save is saved ([`Effect::SaveAll`]), or was
    /// tried: what failed is reported on its own.
    SavedAll,
    /// Files the shell read were damaged, and came back from their `.bak`
    /// (NFR-REL-02), which now stands in their place.
    Restored { files: Vec<PathBuf> },
    /// A damaged scan to start over ([`Effect::StartOver`]): its
    /// folder's RAW files now, to make it anew from once its state is set
    /// aside.
    StartingOver { scan: ScanId, files: Vec<RawFile> },
    /// A flat-field frame checked ([`Effect::CheckFlat`]).
    FlatChecked { check: FlatReport },
    /// The key map written to a file ([`Effect::WriteKeyMap`]), or why it
    /// couldn't be.
    KeyMapWritten {
        path: PathBuf,
        problem: Option<FileProblem>,
    },
    /// A key map file read ([`Effect::ReadKeyMap`]): what it holds, or why
    /// it can't be read.
    KeyMapRead {
        overrides: Vec<KeyOverride>,
        problem: Option<StateProblem>,
    },
    /// A sample couldn't be taken ([`Effect::SampleNeutral`],
    /// [`Effect::SampleBase`]): of `scan`'s frame of `file`, and why.
    SampleFailed {
        scan: ScanId,
        file: String,
        problem: SampleProblem,
    },
    /// The camera a RAW file's metadata names ([`Effect::ReadCamera`]).
    CameraRead { camera: Option<String> },
    /// A scan's earlier settings, read ([`Effect::ReadEarlier`]): the newest
    /// saved first.
    EarlierRead { earlier: Vec<EarlierSettings> },
    /// A folder's state set aside ([`Effect::SetAside`]), or why it
    /// couldn't be: nothing moved then.
    SetAside {
        folder: PathBuf,
        problem: Option<FileProblem>,
    },
    /// A scan's earlier settings of `name`, read without changing anything,
    /// and its folder's RAW files ([`Effect::PeekEarlier`]); none when
    /// there are none of that name.
    EarlierPeeked {
        scan: ScanId,
        name: String,
        settings: Option<FolderSettings>,
        files: Vec<String>,
    },
    /// A scan's earlier settings of `name` brought back
    /// ([`Effect::BringBack`]): its folder's RAW files and the state it
    /// carries now, the settings it had set aside as `set_aside` (if it had
    /// any), where that state is kept, and the files of it that came back
    /// from their `.bak`.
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
    /// A scan's earlier settings couldn't be brought back
    /// ([`Effect::BringBack`]): nothing moved.
    NotBroughtBack {
        folder: PathBuf,
        problem: FileProblem,
    },
    /// A variant's analysis at revision `rev`: the film base sampled from
    /// its frames (when its base is automatic) and the roll levels
    /// (FR-CONV-02, FR-LVL-01), and what it found of the frames it was to
    /// decide the skip of: blank or not (FR-LAB-19). The base and levels
    /// leave the blank ones out.
    Analysed {
        scan: ScanId,
        variant: VariantId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        base: Option<[f32; 3]>,
        /// Each frame's scan exposure, in stops from the roll's, where it
        /// differs (FR-CONV-02): what its base follows.
        exposure: BTreeMap<FrameId, f32>,
        roll: Option<Levels>,
        blanks: Vec<FoundBlank>,
    },
    /// An analysis read a frame's RAW file: its proxies were made or found
    /// in the cache, or the file couldn't be read (`problem`). What an
    /// import's progress counts (FR-IMP-04).
    FrameRead {
        scan: ScanId,
        frame: FrameId,
        problem: Option<FileProblem>,
    },
    /// A frame couldn't be rendered at revision `rev` (NFR-REL-03).
    RenderFailed {
        scan: ScanId,
        variant: VariantId,
        frame: FrameId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        problem: FileProblem,
    },
    /// A variant's analysis at revision `rev` found no film base and levels.
    AnalysisFailed {
        scan: ScanId,
        variant: VariantId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        problem: AnalysisProblem,
    },
    /// A variant's analysis at revision `rev` found a frame on its capture
    /// (FR-GEO-01): its corners, `Unsure` when it needs a check, or `None`
    /// when there was no film. The core writes them into the frame in every
    /// variant, except over corners placed by hand. `edges`: the lines on
    /// the capture that could be the frame's sides, in full-resolution
    /// pixels, which corners moved by hand are fitted to (FR-GEO-09).
    FrameDetected {
        scan: ScanId,
        variant: VariantId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        frame: FrameId,
        corners: Option<Corners>,
        edges: Edges,
    },
    /// Pick neutral's sample of a region (FR-LAB-18): its mean `N` per
    /// channel with the frame's levels and no Lab steps.
    NeutralSampled {
        scan: ScanId,
        variant: VariantId,
        frame: FrameId,
        n: [f32; 3],
        apply: bool,
    },
    /// The base eyedropper's sample of a region (FR-CONV-03): what it lies
    /// on, and its base when there is film.
    BaseSampled {
        scan: ScanId,
        variant: VariantId,
        frame: FrameId,
        on: Surface,
        base: Option<[f32; 3]>,
        apply: bool,
    },
    /// Flat-field files the core asked about ([`Effect::CheckFlats`]), or
    /// all of them again: whether each is there ([`FlatState::Found`] or
    /// missing), then how each one there is exposed.
    FlatsChecked { flats: Vec<FlatCheck> },
    /// Scans' flat-field files that weren't where their setups say, found
    /// beside their RAW files ([`Effect::FindFlats`]): the scans point to
    /// them from now on.
    FlatsBeside { flats: Vec<FlatBeside> },
    /// The import's flat-field checked against its folder at revision `rev`
    /// ([`Effect::CheckImportFlat`]).
    ImportFlatChecked {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        check: FlatReport,
    },
    /// Whether an export's destination can be written to: the folder, or
    /// its nearest existing parent when it isn't there yet
    /// ([`Effect::CheckDestination`]).
    DestinationChecked { folder: PathBuf, writable: bool },
    /// The shell started writing a frame of an export.
    ExportFrameStarted { job: JobId, frame: FrameId },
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

/// What a render found in a frame, computed in Rust on a subsample (§9.4):
/// the histogram, the exposure verdict's inputs and the clipping.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct RenderStats {
    /// One histogram per output channel (R, G and B, or one for B&W), over
    /// the encoded output range in equal bins, the end bins excluding
    /// clipped pixels.
    pub histogram: Vec<Vec<f32>>,
    /// Share of pixels clipped at black and at white, 0–1.
    pub clip_low: f32,
    pub clip_high: f32,
    /// Mean tone relative to middle grey, in EV.
    pub ev: f32,
    /// The levels the render used (stage 7), which locking a frame's
    /// levels takes (FR-LVL-03). None for the negative view.
    pub levels: Option<Levels>,
    /// Where the render put black and white: the levels in use with the
    /// fine-tune on top, which Edit's levels view marks. None for the
    /// negative view.
    pub points: Option<Levels>,
    /// A histogram per channel of the frame's uncorrected density, 0 to
    /// 2.2 D in equal bins: what Edit's levels view draws its points on.
    /// Empty for the negative view.
    pub density: Vec<Vec<f32>>,
}

/// One input to the core: a command, or a fact from the shell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(tag = "kind", content = "input", rename_all = "camelCase")]
pub enum Input {
    Command(Command),
    Fact(Fact),
}

/// An action on a frame of the open scan (§5.3, §9.3). The step sizes and
/// the ×4 multiplier come from the preferences; the UI never computes a
/// correction itself.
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
        /// The run it is a step of: the key held, or pressed again quickly,
        /// on the same frame.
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
    /// Accept every frame of the frame's strip that isn't skipped (FR-LAB-14).
    AcceptStrip,
    /// The frame's steps on every other frame that isn't accepted or skipped
    /// (FR-LAB-09).
    ApplyToRemaining,
    /// A setting changed with its control (the registry, [`crate::controls`]):
    /// set, nudged or reset. A variant's setting changes the variant, every
    /// frame's; a preference is `set_preference`'s.
    Control {
        control: Control,
        op: Op,
        /// The run it is a step of: a drag, or a key's, as `Step`'s.
        #[cfg_attr(feature = "ts", ts(optional))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        run: Option<RunId>,
    },
    /// `Ctrl+⌫`: every correction off but the geometry: the Lab steps, the
    /// levels back to auto, the fine-tune gone.
    ResetCorrections,
    /// C, M and Y back to 0 ("Reset colour").
    ResetColour,
    /// The black and white points by hand back to 0 (fine-tune off).
    ResetFineTune,
    /// The crop, normalised in the frame view (`view=frame`, §9.4), kept at
    /// the format's aspect inside the picture (FR-GEO-02).
    SetCrop { crop: Crop },
    /// The largest crop again.
    ResetCrop,
    /// The frame's corners placed by hand, TL, TR, BR, BL, normalised in
    /// the capture view (FR-GEO-01, FR-LENS-04). With the preference on,
    /// they teach their run of the roll too (FR-GEO-11).
    PlaceCorners { corners: [[f32; 2]; 4] },
    /// The frame's corners, placed by hand, teach its run of the roll the
    /// frame's size, or stop (FR-GEO-11): the frames of the run detection
    /// isn't sure of are placed by it, still to check. The frame that taught
    /// before stops, in the same change. Corners not placed teach nothing.
    TeachRoll,
}

impl Action {
    /// The run it is a step of: a Lab step's or a control's, when it says.
    pub fn run(&self) -> Option<RunId> {
        match self {
            Action::Step { run, .. } | Action::Control { run, .. } => *run,
            Action::Accept
            | Action::ToggleAccept
            | Action::ToggleSkip
            | Action::CopyPrevious
            | Action::Reset
            | Action::AcceptStrip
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

/// A run of changes, as the UI numbers it (FR-LAB-11): a key held, or
/// pressed again quickly, or a drag. Its first change is a step to undo,
/// and each later one amends it while it is still the last change to those
/// frames, so the whole run is one step; after another change, or when its
/// first changed nothing, a run's change is a step of its own.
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

/// The fields of a roll's metadata to change. A field left out stays as it
/// is; for `stock` and `seq`, `null` clears it.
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

/// A field that is present, `null` included: `Some(None)`. Serde would
/// otherwise read a present `null` as a missing field.
fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

/// Whether a scan's folder is there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FolderCheck {
    pub scan: ScanId,
    /// The folder looked at: one the scan has left since, relinked, says
    /// nothing of it.
    pub folder: PathBuf,
    pub there: bool,
    /// The scan whose saved state the folder holds, for a scan the core has
    /// read whose folder is there: another scan's means it isn't this
    /// scan's folder any more (FR-LIB-11). `None` when it holds none, it
    /// can't be read, or it wasn't read.
    pub holds: Option<ScanId>,
    /// The RAW files in it now, for a scan the core has read whose folder
    /// is there: what its frames are matched to again (FR-DATA-07). `None`
    /// when they weren't listed.
    pub files: Option<Vec<RawFile>>,
}

/// A library scan whose saved state can't be read, and why (NFR-REL-02).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct UnreadableScan {
    pub scan: ScanId,
    pub problem: StateProblem,
}

/// A folder to import (FR-IMP-01), as the shell found it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FolderImport {
    pub path: PathBuf,
    /// Its RAW files, in any order: the core puts them in frame order
    /// (FR-IMP-01). The setup's flat-field is among them if it is in the
    /// folder, and the core leaves it out of the frames.
    pub files: Vec<RawFile>,
    pub target: ImportTarget,
    pub setup: Option<SetupDraft>,
    /// The recipe a new scan's first variant starts with, by name (FR-ADJ-06).
    pub recipe: Option<String>,
    pub scan_date: Option<Date>,
    /// The state the folder already carries.
    pub state: FolderState,
    /// What to do with it, as the person chose (FR-IMP-09). None: the
    /// folder had none when it was listed.
    pub settings: Option<SettingsChoice>,
    /// The settings the folder has, read without changing anything, when
    /// the person chose to start over: they're set aside before the folder
    /// is imported as new ([`Effect::SetAside`]), and `state` is fresh.
    pub aside: Option<FolderSettings>,
}

/// What an import does with the settings a folder already has (FR-IMP-09):
/// the person's answer when it asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum SettingsChoice {
    /// Imported with them: the scan and its roll come back as they were. A
    /// folder without any is imported as new.
    Keep,
    /// Set aside in the folder, nothing deleted, and the folder imported as
    /// new.
    StartOver,
}

/// What a folder holds of its own saved state (FR-LIB-12, NFR-REL-02).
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
    /// Its scan and variants, migrated first if they were older.
    Saved { scan: Box<ExistingScan> },
    /// Saved state that can't be read. It is never written over.
    Unreadable { problem: StateProblem },
}

/// Why a folder's saved state can't be read (NFR-REL-02).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StateProblem {
    /// Written by a newer version of the app: its schema version is
    /// `found`, and this one reads up to `supported`.
    Newer {
        file: PathBuf,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        found: u64,
        supported: u32,
    },
    /// Damaged, and its `.bak` too, or it has none.
    Damaged { file: PathBuf },
    /// There, but it can't be read: its permissions, a failing drive.
    Unreadable { file: PathBuf, problem: FileProblem },
}

/// What went wrong with a file (NFR-REL-03), for the UI to word. What the
/// system said is in the log (FR-HELP-04).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum FileProblem {
    NotFound,
    /// The app isn't allowed to read or write it.
    NoPermission,
    DiskFull,
    /// Its disk or folder can't be written to.
    ReadOnly,
    /// It isn't a RAW file the app reads, or it's damaged.
    NotRaw,
    /// Reading or writing it failed otherwise.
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

/// Why a document couldn't be saved (FR-DATA-03), for the UI to word.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SaveProblem {
    /// Writing its file failed.
    File { problem: FileProblem },
    /// The file there was saved by a newer version of the app, which this
    /// one doesn't write over (NFR-REL-02).
    Newer {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        found: u64,
        supported: u32,
    },
    /// Its scan's folder is gone (FR-LIB-11).
    FolderGone,
}

/// Why a frame shows no picture (NFR-REL-03), for the UI to word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FrameProblem {
    /// Its RAW file can't be read.
    Unreadable { problem: FileProblem },
    /// It was read, but couldn't be rendered.
    NotRendered { problem: FileProblem },
}

/// Why a variant's analysis found no film base and levels (FR-CONV-02).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum AnalysisProblem {
    /// No frame showed the film base: the base eyedropper sets one
    /// (FR-CONV-03).
    NoBase,
}

/// The scan setup an import asks for (FR-IMP-06, FR-LENS-02): the core
/// reuses the setup with this name and flat-field, or saves a new one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct SetupDraft {
    pub name: String,
    pub flat: Option<PathBuf>,
    /// Whether the film faced the camera emulsion side, so its captures are
    /// mirrored (FR-GEO-03). `None` keeps the setup's: a new one isn't.
    pub mirrored: Option<bool>,
}

/// A scan folder's own state, found when it is imported: it keeps its scan
/// ID, frames and variants, and joins its own roll, which comes back if the
/// library doesn't have it (FR-LIB-12).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ExistingScan {
    pub file: ScanFile,
    pub variants: Vec<Variant>,
}

/// A folder as the shell found it for a relink: its RAW files in frame
/// order, and the state it carries, if any.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FoundFolder {
    pub path: PathBuf,
    pub files: Vec<RawFile>,
    pub state: FolderState,
}

/// Where another offline scan would be, and what's there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FoundScan {
    pub scan: ScanId,
    pub folder: FoundFolder,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ImportTarget {
    /// A new roll with this metadata. Its ID is assigned on import, so the
    /// `id` given here is ignored.
    NewRoll { meta: RollMeta },
    /// Another scan of an existing roll (FR-VER-01).
    ExistingRoll { roll: RollId },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum VariantSource {
    /// A copy of another variant of the same scan.
    Duplicate { variant: VariantId },
    /// Every frame at auto.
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
    Roll { roll: RollId },
    Scan { scan: ScanId },
}

/// The answer to one input.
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
    /// A scan opened. `newer_setup`: its setup was edited since it was made,
    /// which the scan asks about as the user comes to it (FR-LENS-02).
    Opened {
        newer_setup: Option<NewerSetup>,
    },
    /// What the app knows about film and files: the formats, the stock
    /// catalog, the RAW file types it imports (FR-IMP-02), every control
    /// the UI builds (the settings registry), and the template's tokens.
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
    },
    /// What a name field offers, the most likely first.
    Suggestions {
        names: Vec<String>,
    },
    /// A custom stock, saved.
    Stock {
        stock: Stock,
    },
    /// What is wrong with a flat-field frame, if anything (FR-LENS-03); its
    /// brightest channel's peak, as a share of full scale; and, checked
    /// against a folder, the camera of its frames.
    FlatChecked {
        warnings: Vec<FlatWarning>,
        peak: f32,
        camera: Option<String>,
    },
    /// The open scan's camera, if a scan is open and its metadata names one.
    ScanCamera {
        camera: Option<String>,
    },
    Imported {
        roll: RollId,
        scan: ScanId,
    },
    /// The reply comes with the shell's answer to an effect of this input:
    /// the shell tells the core its answer after the batch, and replies
    /// with the core's reply to that. The UI never sees this.
    Pending,
    /// A library scan's earlier settings (FR-DATA-08), the newest saved first.
    EarlierSettings {
        earlier: Vec<EarlierSettings>,
    },
    /// Earlier settings brought back: the scan they are, in its roll, in
    /// the library now; the settings the scan had were set aside as
    /// `set_aside`, if it had any.
    BroughtBack {
        roll: RollId,
        scan: ScanId,
        set_aside: Option<String>,
    },
    /// "Locate…" found the scan, and these other offline scans where they
    /// moved with it. `wrote_state`: the folder had its RAW files but not
    /// its saved state, which was written there.
    Relinked {
        scan: ScanId,
        others: Vec<ScanId>,
        wrote_state: bool,
    },
    /// Pick neutral, not applied: the steps it would set, as the user reads
    /// them (FR-LAB-05).
    NeutralPicked {
        steps: LabCorrection,
    },
    /// The base eyedropper, not applied: what the region lies on, and its
    /// base when there is film. Only the rebate can be used.
    BaseProbed {
        on: Surface,
        base: Option<[f32; 3]>,
    },
    /// A crop in the frame view, as the frame would keep it, and how that
    /// view is turned.
    Crop {
        crop: Crop,
        turn: ViewTurn,
    },
    /// A frame's corners as fitted, TL, TR, BR, BL normalised in the
    /// capture view.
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
    /// How a setup renders a scan differently from the scan's copy of it
    /// (FR-LENS-02): what changing the scan's setup to it changes, or would.
    SetupChanges {
        changes: Vec<SetupChange>,
    },
    /// What a variant deleted, or a roll or scan removed, does to its roll,
    /// or would do: where the roll's pick moves (FR-VER-03), when what goes
    /// is the pick's and the roll stays.
    Removal {
        pick: Option<Pick>,
    },
    /// An undo or redo with nothing to undo or redo.
    Nothing,
    /// How many frames an action, undo or redo changed.
    Changed {
        frames: u32,
    },
    /// The GPU self-test's patches.
    GpuFixtures {
        c41: GpuPatch,
        bw: GpuPatch,
    },
    /// A new scan setup.
    Setup {
        setup: ScanSetup,
    },
    /// A new recipe, as the library keeps it.
    Recipe {
        recipe: Recipe,
    },
    /// A new export preset.
    ExportPreset {
        preset: ExportPreset,
    },
    Variant {
        variant: Box<VariantView>,
    },
    /// A frame's name by the template.
    NamePreview {
        preview: NamePreview,
    },
    /// What an export would do.
    ExportPlan {
        plan: Box<ExportPlan>,
    },
    /// An export is queued.
    ExportStarted {
        job: JobId,
    },
    /// A key map read from a file (`ReadKeyMap`).
    KeyMap {
        overrides: Vec<KeyOverride>,
    },
}

/// A RAW file in a folder to import, as the shell read it (FR-IMP-02): its
/// metadata, not its image data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct RawGlance {
    pub name: String,
    /// The camera its metadata names, as "Nikon Z 6II".
    pub camera: Option<String>,
    /// EXIF `DateTimeOriginal`: when it was scanned.
    pub captured: Option<DateTime>,
    /// How the scanning camera exposed it, from its EXIF; `None` when that
    /// doesn't record the time.
    pub exposure: Option<Exposure>,
    /// How far it is from an even, featureless frame, from its embedded
    /// thumbnail or else its RAW data at proxy size
    /// (`halid_core::flatfield::unevenness`); `None` when unknown.
    pub unevenness: Option<f32>,
}

/// A folder beside one to import, in the same parent (FR-IMP-01).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
pub struct Neighbour {
    pub path: PathBuf,
    /// How many RAW files it holds.
    pub files: u32,
}

/// A folder to import while its RAW files are read (FR-IMP-01).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FolderReading {
    pub path: PathBuf,
    /// How many RAW files it holds, and how many of them have been read.
    pub files: u32,
    pub read: u32,
}

/// A folder about to be imported, summed up from what the shell read of it
/// (FR-IMP-02, [`crate::folder`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FolderListing {
    pub path: PathBuf,
    /// The RAW files, in frame order (FR-IMP-01), the flat-field included.
    pub files: Vec<String>,
    /// The camera that made them, when their metadata names one.
    pub camera: Option<String>,
    /// The first and last capture time, when the files record them.
    pub captured: Option<CaptureWindow>,
    /// The scan date it suggests (FR-LIB-05): its first capture's day.
    pub scan_date: Option<Date>,
    /// A file that looks like a flat-field (even and featureless): offered
    /// as the scan's flat, and left out of the frames if chosen (FR-IMP-06).
    pub flat_field: Option<String>,
    /// The exposures the frames span, when the scanning camera exposed them
    /// differently (FR-IMP-10): each frame's base follows its own only as
    /// well as the camera's nominal settings (§8, stage 4). `None` when they
    /// share one, or don't record it.
    pub varied_exposure: Option<ExposureRange>,
    /// The settings the folder already has, read without changing anything,
    /// and what importing it asks (FR-IMP-09); none when it has none.
    pub settings: Option<FoundSettings>,
    /// The answers its settings take ([`FoundSettings::answers`]), the main
    /// one first: none when it has none, or when they can't be imported nor
    /// moved.
    pub answers: Vec<SettingsAnswer>,
    /// What starting over sets its settings aside as, `<.halid>.<name>`
    /// beside its RAW files ([`FoundSettings::set_aside_as`]); none when
    /// they can't be.
    pub set_aside_as: Option<String>,
    /// The folders beside it, its own among them, to step through
    /// (FR-IMP-01): its parent's folders that hold RAW files, by name.
    pub beside: Vec<Neighbour>,
}

/// The settings a folder to import already has, as the shell read them
/// (FR-LIB-12): the core makes them [`FoundSettings`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FolderSettings {
    /// A scan's: its roll, its frames and when it was scanned. `saved` is
    /// when they were last written, in seconds since 1970 (UTC): the newest
    /// of their files.
    Saved {
        scan: Box<ScanBrief>,
        #[cfg_attr(feature = "ts", ts(type = "number | null"))]
        saved: Option<u64>,
    },
    /// Saved state that can't be read (NFR-REL-02).
    Unreadable { problem: StateProblem },
}

/// Settings set aside in a scan's folder by start over (FR-DATA-08),
/// `<.halid>.<name>` beside its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct EarlierSettings {
    /// "previous", "previous-2", "damaged"…
    pub name: String,
    /// What they are, read without changing anything: every file of them.
    pub settings: FolderSettings,
}

/// The settings a folder to import already has, and so what importing it
/// asks (FR-IMP-09): the core's reading of [`FolderSettings`] against the
/// library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FoundSettings {
    /// A scan's, not in the library: kept, the scan and its roll coming
    /// back as they were, or set aside and the folder imported as new.
    Saved {
        scan: Box<ScanBrief>,
        #[cfg_attr(feature = "ts", ts(type = "number | null"))]
        saved: Option<u64>,
    },
    /// A scan the library has, in `roll`: the one to work on. It isn't
    /// imported again.
    InLibrary { roll: RollId, scan: ScanId },
    /// Damaged with no good copy (NFR-REL-02): only set aside, as
    /// `.halid.damaged`, and the folder imported as new.
    Damaged { problem: StateProblem },
    /// Saved by a newer version, or unreadable: not the app's to import
    /// or move.
    Blocked { problem: StateProblem },
}

/// The scan setup of the import being set up (FR-IMP-06), as its setup
/// step chose it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ImportSetup {
    /// The setup's name: the library's of that name, or a new one. None:
    /// the last used setup's.
    pub setup: Option<String>,
    pub flat: FlatChoice,
    /// The file "Choose another file…" picked, kept while another choice is
    /// made.
    pub flat_file: Option<PathBuf>,
    /// Whether the film faced the camera emulsion side (FR-GEO-03). None:
    /// as the setup has it.
    pub mirrored: Option<bool>,
}

/// Where an import's flat-field comes from.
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

/// What to change of an import's scan setup; what's left out stays.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase", default)]
pub struct ImportPatch {
    /// Another setup, by name: the film's side follows it again, unless
    /// `mirrored` says.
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

/// The import being set up, as its steps show it: its scan setup as
/// chosen, and what follows from it and from the folder listed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ImportView {
    pub chosen: ImportSetup,
    /// The setup's name: the one chosen, or the last used setup's; empty
    /// when the library has none yet.
    pub setup: String,
    /// What a new setup is called when none is typed: after the camera the
    /// folder's files name, "Nikon Z 6II setup", or else "Scan setup".
    pub new_name: String,
    /// The library's setup of that name as the scan will have it, with the
    /// flat-field and the side chosen: what its frames are corrected with
    /// (FR-LENS-02). None for a new setup's name.
    pub copy: Option<ScanSetup>,
    /// The flat-field it suggests (FR-IMP-06): the folder's own, when one
    /// of its files looks like one (FR-IMP-02), or else the setup's.
    pub suggested: Option<SuggestedFlat>,
    /// The flat-field it will use, as chosen.
    pub flat: Option<PathBuf>,
    /// Whether its frames come out flipped back (FR-GEO-03): as chosen, or
    /// as the setup's do.
    pub mirrored: bool,
    /// The files it makes frames of, in frame order: the folder's RAW
    /// files but the flat-field it uses, which is no frame.
    pub frames: Vec<String>,
    /// The flat-field it uses, checked against the folder, once the shell
    /// has ([`Command::CheckImportFlat`]).
    pub check: Option<FlatReport>,
}

/// An import's flat-field as the shell checked it against the folder's
/// frames (FR-LENS-03).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FlatReport {
    /// What is wrong with it, if anything; its brightest channel's peak, as
    /// a share of full scale; and the camera of the folder's frames. Its
    /// picture is served from now on (`fc://flat`, §9.4).
    Checked {
        warnings: Vec<FlatWarning>,
        peak: f32,
        camera: Option<String>,
    },
    /// Why it can't be checked: it can't be read, say.
    Refused { error: CommandError },
}

/// The flat-field an import suggests, and where it comes from.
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
    /// The setup's.
    Setup,
}

/// What start over sets settings that read aside as, `<.halid>.previous`.
pub const ASIDE_PREVIOUS: &str = "previous";
/// What start over sets damaged settings aside as, `<.halid>.damaged`
/// (NFR-REL-02).
pub const ASIDE_DAMAGED: &str = "damaged";

impl FoundSettings {
    /// What starting over sets settings like these aside as, when it can.
    pub fn set_aside_as(&self) -> Option<&'static str> {
        match self {
            FoundSettings::Saved { .. } => Some(ASIDE_PREVIOUS),
            FoundSettings::Damaged { .. } => Some(ASIDE_DAMAGED),
            FoundSettings::InLibrary { .. } | FoundSettings::Blocked { .. } => None,
        }
    }

    /// What importing a folder asks of settings like these (FR-IMP-09):
    /// the answers they take, the main one first.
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

/// An answer to what an import does with the settings a folder has
/// (FR-IMP-09).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum SettingsAnswer {
    /// Import it with them ([`SettingsChoice::Keep`]).
    Keep,
    /// Set them aside and import it as new ([`SettingsChoice::StartOver`]).
    StartOver,
    /// A library scan's: go to its roll page.
    OpenRoll,
    /// A library scan's: a new variant of it from auto.
    NewVariant,
}

/// The least and most of each setting the frames of a folder were exposed
/// at (FR-IMP-10), the flat-field left out: the f-number and the ISO speed
/// when the files record them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
pub struct ExposureRange {
    /// Seconds.
    pub time: Span,
    pub aperture: Option<Span>,
    pub iso: Option<Span>,
}

/// The least and the most of a value.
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

/// Why a command was refused. The UI words the message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CommandError {
    #[error("no such {what:?}: {id}")]
    NotFound { what: Thing, id: String },
    /// The scan's folder is offline: frames can't be edited (FR-LIB-11).
    #[error("scan {scan} is offline")]
    Offline { scan: ScanId },
    #[error("no scan is open")]
    NoOpenScan,
    /// C, M, Y and S do nothing on B&W (FR-LAB-13).
    #[error("{control:?} is inactive on B&W")]
    Inactive { control: LabControl },
    /// A scan keeps at least one variant.
    #[error("a scan keeps at least one variant")]
    LastVariant,
    #[error("a name can't be empty")]
    EmptyName,
    /// Another scan setup has that name.
    #[error("a setup is already called {name}")]
    NameTaken { name: String },
    /// A folder to import holds no RAW files.
    #[error("the folder holds no RAW files")]
    EmptyFolder,
    /// A file couldn't be read as a RAW (a flat-field to check, say).
    #[error("{file}: {problem:?}")]
    Unreadable { file: String, problem: FileProblem },
    /// A file the user chose couldn't be written: a key map exported.
    #[error("{file:?} couldn't be written: {problem:?}")]
    NotWritten { file: PathBuf, problem: FileProblem },
    /// A sampler's region holds no pixels to sample: it's all holder or
    /// outside the frame.
    #[error("the region has no pixels to sample")]
    EmptyRegion,
    /// A folder to import is a scan the library already has.
    #[error("scan {scan} is already in the library")]
    AlreadyInLibrary { scan: ScanId },
    /// A folder to import has settings the import wasn't told what to do
    /// with (FR-IMP-09): it was listed without them. Nothing changed; the
    /// UI asks.
    #[error("the folder has settings the import didn't ask about")]
    SettingsFound,
    /// The scan's files aren't loaded: the shell loads [`crate::Core::needs`]
    /// first.
    #[error("scan {scan} isn't loaded")]
    NotLoaded { scan: ScanId },
    /// A value a control doesn't take: out of its choices, or of the wrong
    /// kind.
    #[error("{control:?} doesn't take that value")]
    BadValue { control: Control },
    /// A control another scope's command changes (preferences go through
    /// `set_preference`).
    #[error("{control:?} is a {scope:?} setting")]
    WrongScope { control: Control, scope: Scope },
    /// A control that does nothing here: the B&W source on C-41.
    #[error("{control:?} does nothing here")]
    InactiveControl { control: Control },
    /// Locking levels takes those of the frame's last render, and it hasn't
    /// rendered yet.
    #[error("the frame hasn't rendered yet")]
    NotRendered,
    /// The base eyedropper's region isn't on the rebate (FR-CONV-03).
    #[error("the region is on the {on:?}, not the rebate")]
    NotOnRebate { on: Surface },
    /// No settings were copied to paste.
    #[error("nothing is copied")]
    NothingCopied,
    /// Pick neutral before the roll's analysis has found its film base and
    /// levels, which the sample is taken through (FR-LAB-18, FR-IMP-04).
    #[error("scan {scan} isn't analysed yet")]
    NotAnalysed { scan: ScanId },
    /// A frame whose capture's size isn't known yet: it hasn't rendered.
    #[error("the frame's capture hasn't rendered yet")]
    NoCapture,
    /// "Locate…" chose a folder that holds another scan, or RAW files that
    /// aren't this scan's.
    #[error("the folder holds a different scan")]
    NotThisScan {
        expected: Box<ScanBrief>,
        found: Box<ScanBrief>,
    },
    /// A folder's saved state can't be read (NFR-REL-02): a scan to open,
    /// a folder to import or "Locate…"'s choice. Nothing is written there.
    #[error("the saved state can't be read: {problem:?}")]
    UnreadableState { problem: StateProblem },
    /// "Locate…" chose a folder with this scan's RAW files but not its saved
    /// state, which the core hasn't loaded either: its corrections would be
    /// lost.
    #[error("the folder has scan {scan}'s RAW files but not its saved state")]
    NoSavedState { scan: ScanId },
    /// "Start over" on a scan whose saved state isn't damaged: it reads, or
    /// it can't be read for another reason (saved by a newer version, or its
    /// permissions), which starting over wouldn't mend.
    #[error("scan {scan}'s saved state isn't damaged")]
    NotDamaged { scan: ScanId },
    /// An export can't start, for this reason (its plan's).
    #[error("the export can't start: {block:?}")]
    ExportBlocked { block: ExportBlock },
    /// The offer isn't one the plan makes: nothing to export.
    #[error("nothing to export")]
    NothingToExport,
}

/// A scan as "Locate…" tells it apart: its roll, its frames and when it
/// was scanned. A folder of RAW files without saved state has only its
/// files' count.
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
    /// The scan a folder's saved state describes.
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
    /// An export job.
    Job,
    /// A scan's earlier settings, set aside by start over (FR-DATA-08).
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

/// What the core offers the user ([`Event::Suggested`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Suggestion {
    /// A second frame of the open variant flipped by hand: the scan's
    /// captures may be mirrored, which `flip_scan` puts right (FR-GEO-03).
    FlipScan { scan: ScanId },
}

/// The setup a scan was made with, edited since (FR-LENS-02): what opening
/// the scan asks about. `SetScanSetup` takes the setup as it is now,
/// `KeepScanSetup` keeps the scan's copy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct NewerSetup {
    pub setup: String,
    pub name: String,
    /// How it renders differently from the scan's copy.
    pub changes: Vec<SetupChange>,
}

/// How a setup renders differently from a scan's copy of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SetupChange {
    /// Its captures are mirror images now, or no longer (FR-GEO-03).
    Mirrored { now: bool },
    /// Another flat-field file, or none (FR-LENS-03).
    FlatField { now: Option<String> },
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
    /// The whole library: every roll, which scans are offline and which
    /// can't be read, the custom stocks, the scan setups, and the
    /// flat-field files the setups and scans use, as checked.
    Library {
        rolls: Vec<RollEntry>,
        offline: Vec<ScanId>,
        unreadable: Vec<UnreadableScan>,
        custom_stocks: Vec<Stock>,
        setups: Vec<SetupView>,
        flats: Vec<FlatCheck>,
    },
    /// These rolls changed (`library_updated`).
    RollsChanged {
        rolls: Vec<RollEntry>,
    },
    RollsRemoved {
        rolls: Vec<RollId>,
    },
    /// A scan went offline or came back (`scan_offline` / `scan_online`).
    ScanStatus {
        scan: ScanId,
        offline: bool,
    },
    /// A scan's saved state can't be read (NFR-REL-02), or reads again
    /// (`problem` none): the scan doesn't open until it does.
    ScanUnreadable {
        scan: ScanId,
        problem: Option<StateProblem>,
    },
    CustomStocks {
        stocks: Vec<Stock>,
    },
    /// The scan setups, the last used first (FR-IMP-06).
    Setups {
        setups: Vec<SetupView>,
    },
    /// The recipes, in the order they were made, and the one last used with
    /// each stock, by its ID (FR-ADJ-06): at start-up, and whenever they
    /// change.
    Recipes {
        recipes: Vec<Recipe>,
        by_stock: BTreeMap<String, String>,
    },
    /// The export presets (FR-EXP-08), and whether the settings in use have
    /// changed since the chosen one (the preferences name it): at start-up,
    /// and whenever either changes.
    ExportPresets {
        presets: Vec<ExportPreset>,
        changed: bool,
    },
    /// Flat-field files checked again (FR-LENS-03).
    Flats {
        flats: Vec<FlatCheck>,
    },
    /// The user's preferences: at start-up, and whenever they change.
    Preferences {
        preferences: Preferences,
        controls: Values,
    },
    /// An import's progress (FR-IMP-04), by stage: of its `total` frames,
    /// how many were read, found on their captures (`check` has those
    /// detection was unsure of, FR-GEO-01) and rendered. The files that
    /// couldn't be read (`failed`) count in every stage. It's `done` once
    /// every frame is read: the roll opens, and its frames are found and
    /// rendered as they're used. It's reported until every frame is
    /// rendered.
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
    /// The folder being read to import, and how far it has got (FR-IMP-01):
    /// from when it's chosen until it's summed up, another is chosen, or
    /// the import lets it go (none).
    FolderReading {
        reading: Option<FolderReading>,
    },
    /// The folder to import, summed up once it's read (FR-IMP-02): it stays
    /// until another is, or the import lets it go (none).
    FolderListed {
        listing: Option<FolderListing>,
    },
    /// The import being set up, as its steps show it: at start-up, and
    /// whenever its scan setup, its folder or the setups change.
    Import {
        import: ImportView,
    },
    /// The library query's result.
    LibraryView {
        view: LibraryView,
    },
    /// A scan was opened: its full state.
    ScanOpened {
        snapshot: Box<ScanSnapshot>,
    },
    ScanClosed,
    /// These frames of the open scan changed (`frame_updated`).
    FramesChanged {
        frames: Vec<FrameView>,
    },
    /// The open variant's own settings changed.
    VariantChanged {
        variant: VariantView,
    },
    /// A frame of the open scan was rendered (`frame_rendered`).
    FrameRendered {
        frame: FrameId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        stats: RenderStats,
    },
    /// A document couldn't be saved (FR-DATA-03): the change stays in
    /// memory, and the shell tries again with the next change.
    SaveFailed {
        doc: DocRef,
        problem: SaveProblem,
    },
    /// A deleted variant's file couldn't be deleted: the variant is back,
    /// as it still is in its folder.
    VariantNotDeleted {
        scan: ScanId,
        variant: VariantId,
        problem: SaveProblem,
    },
    /// Where a scan's state is kept when its folder can't take it, or
    /// `None` once it's in the folder again (FR-DATA-02).
    ScanKeptAt {
        scan: ScanId,
        at: Option<PathBuf>,
    },
    /// Files that were damaged came back from their `.bak` (NFR-REL-02):
    /// the last change before the damage may be missing.
    Restored {
        files: Vec<PathBuf>,
    },
    /// Something to offer the user, once, as it becomes likely they want it.
    Suggested {
        suggestion: Suggestion,
    },
    /// Frame `frame`'s corners, placed by hand, taught its run of the roll
    /// (FR-GEO-11), and the analysis that followed placed `frames` of the
    /// frames to check again by them.
    Taught {
        frame: u32,
        frames: u32,
    },
    /// Where previews render: at start-up, and whenever that changes.
    PreviewMode {
        mode: PreviewMode,
    },
    /// What "Copy" kept, and the groups a plain paste takes (FR-ROLL-01,
    /// -02): when a frame is copied, and when a paste chooses other groups.
    Clipboard {
        copied: Box<Copied>,
    },
    /// The user's key map changes (FR-KEY-06): at start-up, and whenever they change.
    KeyMap {
        overrides: Vec<KeyOverride>,
    },
    /// Every export job: running, waiting, then finished (FR-EXP-05).
    Exports {
        jobs: Vec<JobView>,
    },
    /// A frame of an export job ended: where its file went, or why it
    /// didn't. `halid convert` reports each file by it.
    FrameExported {
        job: JobId,
        frame: FrameId,
        outcome: FrameOutcome,
    },
}

/// A frame's settings kept to paste (FR-ROLL-01), as the paste dialog shows
/// them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Copied {
    pub frame: FrameId,
    /// Its frame number, from 1.
    pub index: u32,
    pub edit: FrameEdit,
    /// Its settings as its controls read them: straighten and rotate as its
    /// scan showed them (FR-GEO-03, -04).
    pub controls: Values,
    /// Its Lab steps as the user reads them (FR-LAB-05).
    pub steps: LabCorrection,
    /// What a plain paste takes: the last groups chosen, every group at first.
    pub groups: Vec<PasteGroup>,
}

/// The open scan, whole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ScanSnapshot {
    pub roll: RollId,
    pub scan: Scan,
    pub variant: VariantView,
    /// In frame order.
    pub frames: Vec<FrameView>,
    /// Frames per strip, from the roll's format (§5.1).
    pub frames_per_strip: u32,
    pub offline: bool,
    /// Where its state is kept when its folder can't take it (FR-DATA-02).
    pub kept_at: Option<PathBuf>,
}

/// A variant's own settings, without its frames.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct VariantView {
    pub scan: ScanId,
    pub meta: VariantMeta,
    pub base: BaseSettings,
    pub levels: LevelsSettings,
    pub strip: StripState,
    /// Its own settings as the registry reads them, by control.
    pub controls: Values,
    /// Why its last analysis found no base and levels, if it didn't.
    pub problem: Option<AnalysisProblem>,
    /// Its copy of the recipe it uses (FR-ADJ-06), which the header names.
    pub recipe: Option<Recipe>,
}

impl VariantView {
    pub fn of(scan: &ScanId, v: &Variant, problem: Option<AnalysisProblem>) -> Self {
        Self {
            scan: scan.clone(),
            meta: v.meta.clone(),
            base: v.base.clone(),
            levels: v.levels,
            strip: v.strip,
            controls: crate::controls::values(&v.look(), &()),
            problem,
            recipe: v.recipe.clone(),
        }
    }
}

/// One frame of the open scan, as the UI shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FrameView {
    pub id: FrameId,
    /// Frame number in file order, from 1.
    pub index: u32,
    pub file: String,
    pub edit: FrameEdit,
    /// Its Lab steps as the user reads them: `edit.lab` in their step
    /// convention (FR-LAB-05), for readouts. The edit itself is in print
    /// density.
    pub steps: LabCorrection,
    /// Bumped on every change, so previews and memoised tiles know when to
    /// update (§9.4).
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub rev: u64,
    pub can_undo: bool,
    pub can_redo: bool,
    /// From the latest render, when there has been one.
    pub stats: Option<RenderStats>,
    /// Where its overlays sit in the views the UI shows (crop mode, the
    /// corners), once a render has said how big its capture is.
    pub layout: Option<FrameLayout>,
    /// Its stage 5 density, as a digest: GPU previews fetch the density
    /// again when it changes (§9.4).
    pub density: String,
    /// Its settings as the registry reads them, by control.
    pub controls: Values,
    /// Its RAW file isn't in the folder any more, nor found under another
    /// name: the frame keeps its settings (FR-DATA-07).
    pub missing: bool,
    /// Why it shows no picture, if it doesn't (NFR-REL-03).
    pub problem: Option<FrameProblem>,
}

/// A film format and what follows from it (FR-LIB-04, §5.1).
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

/// Which document a [`Doc`] is.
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
    Scan { scan: ScanId },
    Variant { scan: ScanId, variant: VariantId },
}

/// A document to save, with its content: the core's, when the shell writes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Doc {
    /// `library.json` (FR-LIB-02).
    Library { file: LibraryFile },
    /// The config directory's `stocks.json` (FR-LIB-03).
    CustomStocks { file: StocksFile },
    /// The config directory's `setups.json` (FR-LENS-02).
    Setups { file: SetupsFile },
    /// The config directory's `recipes.json` (FR-ADJ-06).
    Recipes { file: RecipesFile },
    /// The config directory's `export-presets.json` (FR-EXP-08).
    ExportPresets { file: ExportPresetsFile },
    /// The config directory's `preferences.json` (FR-DATA-06).
    Preferences { file: PreferencesFile },
    /// The config directory's `keymap.json` (FR-KEY-06).
    KeyMap { file: KeyMapFile },
    /// `<folder>/.halid/scan.json`.
    Scan {
        folder: PathBuf,
        file: Box<ScanFile>,
    },
    /// `<folder>/.halid/variants/<id>.json`.
    Variant {
        folder: PathBuf,
        scan: ScanId,
        variant: Variant,
    },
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

/// A side effect for the shell to carry out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Effect {
    /// Save a document. The shell debounces (FR-DATA-03), and takes its
    /// content from the core ([`Core::document`]) when it writes: a change
    /// costs the same however large the library is (NFR-PERF-08). A later
    /// write or delete of the same document replaces a pending one.
    ///
    /// [`Core::document`]: crate::Core::document
    Write { doc: DocRef },
    /// A scan removed from the library: its previews leave the cache (§9.4).
    /// Its RAW files are `files` in `folder`, or, when the core never had
    /// them loaded, none: the shell looks.
    DropPreviews {
        scan: ScanId,
        folder: PathBuf,
        files: Vec<String>,
    },
    /// Delete a variant's file (FR-VER-02). Removing a roll or a scan from
    /// the library never deletes files (FR-LIB-02).
    DeleteVariant {
        folder: PathBuf,
        scan: ScanId,
        variant: VariantId,
    },
    /// Read a scan's folder: a command needs the scan, or its folder is
    /// back, and the core hasn't loaded it (FR-LIB-11). The shell reports
    /// [`Fact::ScanLoaded`], or why it couldn't, after the batch that
    /// asked, and the files that came back from their `.bak`
    /// ([`Fact::Restored`]). `unreadable` is why the core knows its state
    /// can't be read, if it can't: the same found again needn't be logged.
    ReadScan {
        scan: ScanId,
        folder: PathBuf,
        unreadable: Option<StateProblem>,
    },
    /// Look for scans' folders before a command (FR-LIB-11): the one it
    /// opens and the one open, which it may edit, so a folder gone since it
    /// was last looked for is offline before the command, which never waits
    /// for the window's focus to find out. The shell reports
    /// [`Fact::LookedFor`] at once.
    LookFor { folders: Vec<ScanToLoad> },
    /// Check whether an export's destination can be written to
    /// (FR-EXP-10), creating nothing. The shell reports
    /// [`Fact::DestinationChecked`] at once.
    CheckDestination { folder: PathBuf },
    /// Save everything still to save, now (FR-DATA-03): a scan closed, or
    /// one leaves the library and the core forgets it. The shell reports
    /// [`Fact::SavedAll`] after the batch that asked.
    SaveAll,
    /// At start: the thumbnails of scans the library no longer has go
    /// (§9.4), these being every scan it has.
    KeepThumbs { scans: Vec<ScanId> },
    /// Work out a variant's film base and roll levels from its frames: after
    /// import, a new variant, a new film type, or a change of which frames
    /// are skipped (FR-LVL-06). The shell reports [`Fact::Analysed`]. What
    /// it reports carries the analysis's revision, `rev`: once a newer
    /// analysis of the variant is asked for, an older one's is superseded,
    /// and the shell may stop it, as the core drops what it would report.
    Analyse {
        scan: ScanId,
        variant: VariantId,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        source: Source,
        look: VariantLook,
        frames: Vec<AnalyseFrame>,
    },
    /// Render these frames of a variant, each at its revision, with these
    /// settings (§9.4). The shell reports [`Fact::Rendered`] for each.
    Render {
        scan: ScanId,
        variant: VariantId,
        source: Source,
        look: VariantLook,
        lab: LabConfig,
        frames: Vec<RenderFrame>,
    },
    /// Where a scan's frames' RAW files are, in `folder`: what a frame's
    /// embedded preview is read from (FR-IMP-03). An analysis or a render
    /// says so too, but while they wait for the scan's flat-field file to be
    /// found (§9.6) this does, since a preview needs no flat-field: the shell
    /// knows a frame before the UI can ask for its preview.
    FrameFiles {
        scan: ScanId,
        folder: PathBuf,
        frames: Vec<ScanFrame>,
    },
    /// Check these flat-field files: are they there, and how are they
    /// exposed? The shell reports [`Fact::FlatsChecked`], first as soon as
    /// it knows which are there, without reading them: the analyses and
    /// renders of a scan whose file it is wait for that, and not for the
    /// file to be read.
    CheckFlats { flats: Vec<PathBuf> },
    /// Look for loaded scans' flat-field files beside their RAW files
    /// (FR-LENS-03): a setup names its flat-field by where it was, and one
    /// that moved with the scan's folder, or was saved on another computer,
    /// is there by the same name. The shell reports those it found there,
    /// not where the setup says, after the batch that asked
    /// ([`Fact::FlatsBeside`]).
    FindFlats { flats: Vec<FlatBeside> },
    /// Check the import's flat-field against its folder (FR-LENS-03), and
    /// keep its picture for the setup step to show (`fc://flat`, §9.4): the
    /// shell reports [`Fact::ImportFlatChecked`].
    CheckImportFlat {
        flat: PathBuf,
        folder: PathBuf,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
    },
    /// Read each of a folder's RAW files at a glance, to import it
    /// (FR-IMP-02): its metadata, its embedded thumbnail and how even it is.
    /// The shell says how many it has read as it goes
    /// ([`Fact::FolderProgress`]), then reports [`Fact::FolderRead`], each
    /// with the read's revision `rev`. A newer read, or
    /// [`Effect::StopReadingFolder`], supersedes it: the shell may stop
    /// after the files it has started, and the core drops what it reports.
    ReadFolder {
        path: PathBuf,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
        files: Vec<String>,
    },
    /// Stop reading the folder to import: a new import let it go.
    StopReadingFolder,
    /// Check a flat-field frame (FR-LENS-03): its exposure, and against a
    /// folder's first frame when there is one, its camera, size and
    /// orientation. The shell keeps its picture from the same read
    /// (`fc://flat`, §9.4), and reports [`Fact::FlatChecked`] at once.
    CheckFlat {
        flat: PathBuf,
        folder: Option<PathBuf>,
    },
    /// Write the key map changes to a file the user chose (FR-KEY-06); the
    /// shell reports [`Fact::KeyMapWritten`] at once.
    WriteKeyMap {
        path: PathBuf,
        overrides: Vec<KeyOverride>,
    },
    /// Read a key map file the user chose; the shell reports
    /// [`Fact::KeyMapRead`] at once.
    ReadKeyMap { path: PathBuf },
    /// Pick neutral's sample (FR-LAB-18) of a region of a frame, normalised
    /// in its final view: its mean `N` per channel with the frame's levels
    /// and no Lab steps. The shell reports [`Fact::NeutralSampled`], or
    /// [`Fact::SampleFailed`], at once.
    SampleNeutral {
        job: Box<SampleJob>,
        region: Crop,
        apply: bool,
    },
    /// The base eyedropper's sample (FR-CONV-03) of a region of a frame's
    /// capture, normalised: what it lies on, and its base when there is
    /// film. The shell reports [`Fact::BaseSampled`], or
    /// [`Fact::SampleFailed`], at once.
    SampleBase {
        job: Box<SampleJob>,
        region: Crop,
        apply: bool,
    },
    /// Read the folder chosen for `scan` ("Locate…", FR-LIB-11), and those
    /// the other offline scans would be at if they moved with it, those
    /// that are there: their RAW files and saved state. The shell reports
    /// [`Fact::Relink`] at once, then the files of them that came back from
    /// their `.bak` ([`Fact::Restored`]).
    ReadRelink {
        scan: ScanId,
        chosen: PathBuf,
        others: Vec<ScanToLoad>,
    },
    /// Look for scans' folders (FR-LIB-11): whether each is there, and the
    /// RAW files now in those of the scans the core has read, matched to
    /// their frames (FR-DATA-07). The shell looks off its thread, as on a
    /// share that doesn't answer a look waits for its timeout, and reports
    /// [`Fact::FoldersChecked`] once it has: the core asks for one look at
    /// a time.
    CheckFolders { folders: Vec<FolderToCheck> },
    /// Scans whose folders are there: what the shell couldn't save of them
    /// while they were gone is saved now.
    SaveAgain { scans: Vec<ScanId> },
    /// List a folder to import (FR-IMP-01): its RAW files by name, the
    /// settings it has, read without changing anything, and the folders
    /// beside it. The shell reports [`Fact::FolderFound`] at once: none
    /// when it can't be listed.
    ListFolder { path: PathBuf },
    /// Read a scan's earlier settings of `name` (FR-DATA-08), whole, without
    /// changing anything, and its folder's RAW files. The shell reports
    /// [`Fact::EarlierPeeked`] at once.
    PeekEarlier {
        scan: ScanId,
        folder: PathBuf,
        name: String,
    },
    /// Bring back a scan's earlier settings of `name` (FR-DATA-08): what
    /// the scan has still to save is saved, its own settings are set aside
    /// in their place, nothing deleted, and the folder is read again. The
    /// shell reports [`Fact::BroughtBack`], or [`Fact::NotBroughtBack`],
    /// after the batch that asked.
    BringBack {
        scan: ScanId,
        folder: PathBuf,
        name: String,
    },
    /// Put a scan's settings back as they were before a bring back the
    /// core couldn't take: its own, set aside as `own`, back in their
    /// place, and the earlier ones of `name` aside again.
    SwapBack {
        folder: PathBuf,
        own: Option<String>,
        name: String,
    },
    /// Read a folder to import, as [`Command::ImportScan`] asks: its RAW
    /// files, and the state it carries, an M0 one migrated; or, starting
    /// over, its settings, read without changing anything. The shell
    /// reports [`Fact::Import`] at once, then where the state it carries is
    /// kept ([`Fact::KeptAt`]) and the files of it that came back from
    /// their `.bak` ([`Fact::Restored`]).
    ReadImport {
        path: PathBuf,
        target: ImportTarget,
        setup: Option<SetupDraft>,
        recipe: Option<String>,
        scan_date: Option<Date>,
        settings: Option<SettingsChoice>,
    },
    /// List a damaged scan's folder's RAW files, to start it over
    /// (NFR-REL-02). The shell reports [`Fact::StartingOver`] at once.
    StartOver { scan: ScanId, folder: PathBuf },
    /// Read the camera a RAW file's metadata names; the shell reports
    /// [`Fact::CameraRead`] at once.
    ReadCamera { raw: PathBuf },
    /// Read the earlier settings set aside in a scan's folder (FR-DATA-08),
    /// each whole, without changing anything; the shell reports
    /// [`Fact::EarlierRead`] at once.
    ReadEarlier { folder: PathBuf },
    /// Set a folder's saved state aside as `<.halid>.<name>` beside its RAW
    /// files, numbered if one is there, in every place it's kept, nothing
    /// deleted: to start it over (FR-IMP-09, NFR-REL-02). If one can't be
    /// moved, those moved go back. The shell reports [`Fact::SetAside`] at
    /// once, and what asked replies with the core's answer to that.
    SetAside { folder: PathBuf, name: String },
    /// The folder read at revision `rev` is the one to import now
    /// (FR-IMP-01): the shell serves the thumbnails it read of its files
    /// (`listed`, §9.4) from now on, before the UI hears of the listing.
    ShowFolder {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        rev: u64,
    },
    /// Write an export job's frames (§9.5), when its turn comes. The shell
    /// reports each frame as it starts ([`Fact::ExportFrameStarted`]) and
    /// ends ([`Fact::ExportFrameEnded`]).
    Export { job: Box<ExportJob> },
    /// Stop an export after the frames being written, which the shell
    /// still reports; the rest it reports cancelled.
    CancelExport { job: JobId },
}

/// What a scan's frames are rendered from: its files, and its lens and
/// format.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub folder: PathBuf,
    /// The scan setup's flat-field frame, if it has one.
    pub flat: Option<PathBuf>,
    /// The scan setup's k1 and mirror, and the roll's format, for stage 3.
    pub optics: ScanOptics,
}

/// A frame to analyse: its file, and what decides its part in the roll's
/// statistics.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct AnalyseFrame {
    pub frame: FrameId,
    pub file: String,
    /// Where it lies on its capture ([`Geometry::for_roll`]): not how it's
    /// framed, which the roll's statistics don't follow (FR-LVL-05).
    pub geometry: Geometry,
    /// Skipped frames are left out of the base and the roll levels (FR-LAB-08).
    pub skipped: bool,
    /// The analysis decides whether it's skipped: blank, it is (FR-LAB-19).
    /// A frame nobody else has decided the skip of, with the preference on.
    pub find_blank: bool,
}

/// What an analysis found of a frame it was to decide the skip of.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FoundBlank {
    pub frame: FrameId,
    /// `None`: not blank.
    pub blank: Option<Blank>,
}

/// A frame to render, at its revision, with its settings.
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
    /// Its rendered look ([`VariantLook::digest`]): what names its cached
    /// thumbnail.
    pub look: String,
}

/// What one input produced.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub response: Response,
    pub batch: Batch,
    pub effects: Vec<Effect>,
}

/// A contract enum's value by its name in the contract: what a choice or
/// a template's token is called.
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
