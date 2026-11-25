// The contract between the UI and the backend (SPEC §9.3), generated from the
// Rust types in crates/halid-state and crates/halid-core. Do not edit: run
//   FC_UPDATE_CONTRACT=1 cargo test -p halid-state --features ts --test contract

/**
 * An action on a frame of the open scan (§5.3, §9.3). The step sizes and
 * the ×4 multiplier come from the preferences; the UI never computes a
 * correction itself.
 */
export type Action = { "type": "step", control: LabControl, direction: Direction, coarse: boolean, 
/**
 * The run it is a step of: the key held, or pressed again quickly,
 * on the same frame.
 */
run?: RunId, } | { "type": "accept" } | { "type": "toggleAccept" } | { "type": "toggleSkip" } | { "type": "copyPrevious" } | { "type": "reset" } | { "type": "acceptStrip" } | { "type": "applyToRemaining" } | { "type": "control", control: Control, op: Op, 
/**
 * The run it is a step of: a drag, or a key's, as `Step`'s.
 */
run?: RunId, } | { "type": "resetCorrections" } | { "type": "resetColour" } | { "type": "resetFineTune" } | { "type": "setCrop", crop: Crop, } | { "type": "resetCrop" } | { "type": "placeCorners", corners: [[number, number], [number, number], [number, number], [number, number]], } | { "type": "teachRoll" };

/**
 * A frame to analyse: its file, and what decides its part in the roll's
 * statistics.
 */
export type AnalyseFrame = { frame: FrameId, file: string, 
/**
 * Where it lies on its capture ([`Geometry::for_roll`]): not how it's
 * framed, which the roll's statistics don't follow (FR-LVL-05).
 */
geometry: Geometry, 
/**
 * Skipped frames are left out of the base and the roll levels (FR-LAB-08).
 */
skipped: boolean, 
/**
 * The analysis decides whether it's skipped: blank, it is (FR-LAB-19).
 * A frame nobody else has decided the skip of, with the preference on.
 */
findBlank: boolean, };

/**
 * Why a variant's analysis found no film base and levels (FR-CONV-02).
 */
export type AnalysisProblem = "noBase";

/**
 * When a control applies: while another of its scope has one of these
 * values. Shown only then; its value is kept meanwhile.
 */
export type Applies = { control: Control, is: Array<string>, };

export type BaseMode = "auto" | "manual";

export type BaseSettings = { mode: BaseMode, 
/**
 * The scan's base in linear camera RGB (relative to full scale, after
 * flat-field), at the roll's scan exposure. `None` until sampled.
 */
rgb: [number, number, number] | null, 
/**
 * The frame a manual base was sampled from with the eyedropper, by its
 * number (FR-CONV-03).
 */
frame?: number | null, 
/**
 * Each frame's scan exposure, in stops from the roll's, where the
 * scanning camera chose it (FR-CONV-02): what its analysis read of its
 * EXIF. A frame not in it was scanned at the roll's exposure.
 */
exposure?: { [key in FrameId]: number }, };

/**
 * Every event an input produced, applied by the UI as one change.
 */
export type Batch = { seq: number, events: Array<Event>, };

/**
 * What holding `\` shows (FR-VIEW-01).
 */
export type BeforeShows = "auto" | "uncorrected";

/**
 * What the analysis found a frame to be.
 */
export type Blank = "unexposed" | "leader";

/**
 * B&W source channel (FR-CONV-05).
 */
export type BwSource = "luminance" | "r" | "g" | "b";

export type CaptureWindow = { first: IsoDateTime, last: IsoDateTime, };

/**
 * An entry in the built-in catalog.
 */
export type CatalogStock = { id: string, manufacturer: string, 
/**
 * The full name, manufacturer included: "Kodak Portra 400".
 */
name: string, process: Process, iso: number, 
/**
 * The film sizes it is sold in.
 */
formats: Array<FilmSize>, };

/**
 * What the UI asks for, the core's commands (SPEC §9.3). One that needs
 * file I/O or a frame's pixels asks the shell for it with an effect, and
 * replies with its answer to the shell's ([`Reply::Pending`]). So does one
 * that needs something first: the folders it may touch looked for
 * ([`Effect::LookFor`]), then the scans it needs read, an export's
 * destination checked, or what was still to save saved. The core holds
 * it until the shell has answered, then runs it.
 */
export type Command = { "type": "snapshot" } | { "type": "getCatalog" } | { "type": "checkFlat", flat: string, folder: string | null, } | { "type": "exportKeyMap", path: string, } | { "type": "readKeyMap", path: string, } | { "type": "scanCamera" } | { "type": "importScan", path: string, target: ImportTarget, setup: SetupDraft | null, recipe: string | null, scanDate: IsoDate | null, settings: SettingsChoice | null, } | { "type": "bringBack", scan: ScanId, name: string, } | { "type": "relinkScan", scan: ScanId, path: string, } | { "type": "checkScans" } | { "type": "scanFolder", path: string, } | { "type": "startOver", scan: ScanId, } | { "type": "earlierSettings", scan: ScanId, } | { "type": "pickNeutral", frame: FrameId, region: Crop, apply: boolean, } | { "type": "sampleBase", frame: FrameId, region: Crop, apply: boolean, } | { "type": "setLibraryQuery", query: LibraryQuery, } | { "type": "suggestRollName", stock: Stock | null, shot: ShotDates, } | { "type": "suggestNames", field: NameField, typed: string, roll: RollId | null, } | { "type": "updateRollMeta", roll: RollId, patch: RollPatch, } | { "type": "addCustomStock", name: string, process: Process, iso?: number, } | { "type": "setPreferences", preferences: Preferences, } | { "type": "setPreference", control: Control, op: Op, } | { "type": "setKeyMap", overrides: Array<KeyOverride>, } | { "type": "createSetup", name: string, } | { "type": "updateSetup", setup: string, patch: SetupPatch, } | { "type": "setSetupFlat", setup: string, flat: string | null, } | { "type": "deleteSetup", setup: string, } | { "type": "setScanSetup", scan: ScanId, setup: string, apply: boolean, } | { "type": "keepScanSetup", scan: ScanId, } | { "type": "createRecipe", name: string, steps: LabCorrection, } | { "type": "updateRecipe", recipe: string, patch: RecipePatch, } | { "type": "deleteRecipe", recipe: string, } | { "type": "setVariantRecipe", scan: ScanId, variant: VariantId, recipe: string | null, } | { "type": "createExportPreset", name: string, } | { "type": "renameExportPreset", preset: string, name: string, } | { "type": "saveExportPreset", preset: string, } | { "type": "deleteExportPreset", preset: string, } | { "type": "chooseExportPreset", preset: string | null, } | { "type": "relinkFlat", scan: ScanId, flat: string, } | { "type": "createVariant", scan: ScanId, from: VariantSource, name: string | null, } | { "type": "getVariant", scan: ScanId, variant: VariantId, } | { "type": "variantControl", scan: ScanId, variant: VariantId, control: Control, op: Op, } | { "type": "renameVariant", scan: ScanId, variant: VariantId, name: string, } | { "type": "deleteVariant", scan: ScanId, variant: VariantId, apply: boolean, } | { "type": "setPick", roll: RollId, pick: Pick, } | { "type": "removeFromLibrary", target: RemoveTarget, apply: boolean, } | { "type": "libraryUndo" } | { "type": "libraryRedo" } | { "type": "closeFolder" } | { "type": "changeImport", patch: ImportPatch, } | { "type": "checkImportFlat" } | { "type": "openScan", scan: ScanId, variant: VariantId, } | { "type": "closeScan" } | { "type": "applyAction", frame: FrameId, action: Action, } | { "type": "copySettings", frame: FrameId, } | { "type": "paste", frames: Array<FrameId>, groups?: Array<PasteGroup>, } | { "type": "sync", from: FrameId, frames: Array<FrameId>, groups?: Array<PasteGroup>, } | { "type": "applyGeometry", from: FrameId, frames: Array<FrameId>, } | { "type": "fitCrop", frame: FrameId, crop?: Crop, hold: CropHold, drawnIn?: ViewTurn, } | { "type": "fitCorners", frame: FrameId, corners: [[number, number], [number, number], [number, number], [number, number]], hold: CornersHold, how: CornersFit, } | { "type": "detectAgain", frames: Array<FrameId>, } | { "type": "flipScan", frame: FrameId, } | { "type": "undo", frame: FrameId, run?: RunId, } | { "type": "redo", frame: FrameId, run?: RunId, } | { "type": "setActiveFrame", frame: FrameId, } | { "type": "namePreview", frame: FrameId, } | { "type": "planExport", scan: ScanId, variant: VariantId, scope: ExportScope, } | { "type": "export", scan: ScanId, variant: VariantId, offer: ExportOffer, } | { "type": "cancelJob", job: number, } | { "type": "cancelAll" } | { "type": "clearJobs" } | { "type": "gpuFixtures" } | { "type": "reportGpu", report: GpuReport, };

/**
 * Why a command was refused. The UI words the message.
 */
export type CommandError = { "type": "notFound", what: Thing, id: string, } | { "type": "offline", scan: ScanId, } | { "type": "noOpenScan" } | { "type": "inactive", control: LabControl, } | { "type": "lastVariant" } | { "type": "emptyName" } | { "type": "nameTaken", name: string, } | { "type": "emptyFolder" } | { "type": "unreadable", file: string, problem: FileProblem, } | { "type": "notWritten", file: string, problem: FileProblem, } | { "type": "emptyRegion" } | { "type": "alreadyInLibrary", scan: ScanId, } | { "type": "settingsFound" } | { "type": "notLoaded", scan: ScanId, } | { "type": "badValue", control: Control, } | { "type": "wrongScope", control: Control, scope: Scope, } | { "type": "inactiveControl", control: Control, } | { "type": "notRendered" } | { "type": "notOnRebate", on: Surface, } | { "type": "nothingCopied" } | { "type": "notAnalysed", scan: ScanId, } | { "type": "noCapture" } | { "type": "notThisScan", expected: ScanBrief, found: ScanBrief, } | { "type": "unreadableState", problem: StateProblem, } | { "type": "noSavedState", scan: ScanId, } | { "type": "notDamaged", scan: ScanId, } | { "type": "exportBlocked", block: ExportBlock, } | { "type": "nothingToExport" };

/**
 * A setting a control changes.
 */
export type Control = "process" | "bwSource" | "baseMode" | "levelsFrom" | "clipLow" | "clipHigh" | "levels" | "blackR" | "blackG" | "blackB" | "whiteR" | "whiteG" | "whiteB" | "fineTuneLinked" | "perspective" | "straighten" | "rotate" | "flip" | "stepDensity" | "stepColor" | "stepContrast" | "stepSaturation" | "coarseMultiplier" | "invertDensity" | "invertColor" | "keyPreset" | "previewRendering" | "beforeShows" | "theme" | "uiScale" | "skipBlanks" | "teachFromPlaced" | "checkUpdates" | "exportFormat" | "exportCompression" | "exportQuality" | "exportSpace" | "exportSize" | "exportLongEdge" | "exportMetadata" | "exportDestination" | "exportFolder" | "exportTemplate" | "exportIfExists";

/**
 * A control's values.
 */
export type ControlKind = { "type": "range", min: number, max: number, step: number, coarse: number, default: number, unit: Unit, } | { "type": "choice", choices: Array<string>, default: string, } | { "type": "toggle", default: boolean, } | { "type": "text", default: string, maxLength: number, };

/**
 * A control as the UI builds it (the catalog carries them all).
 */
export type ControlSpec = { control: Control, scope: Scope, group: PasteGroup | null, kind: ControlKind, 
/**
 * None: it always applies.
 */
applies: Applies | null, };

/**
 * A setting's value: a toggle, a number, or text: a choice (named as in
 * the contract) or a text setting's own. Its control's kind says which.
 */
export type ControlValue = boolean | number | string;

/**
 * A frame's settings kept to paste (FR-ROLL-01), as the paste dialog shows
 * them.
 */
export type Copied = { frame: FrameId, 
/**
 * Its frame number, from 1.
 */
index: number, edit: FrameEdit, 
/**
 * Its settings as its controls read them: straighten and rotate as its
 * scan showed them (FR-GEO-03, -04).
 */
controls: { [key in Control]?: ControlValue }, 
/**
 * Its Lab steps as the user reads them (FR-LAB-05).
 */
steps: LabCorrection, 
/**
 * What a plain paste takes: the last groups chosen, every group at first.
 */
groups: Array<PasteGroup>, };

/**
 * Where a frame's corners came from.
 */
export type CornerOrigin = "detected" | "unsure" | "placed";

/**
 * A frame's four corners on its capture.
 */
export type Corners = { 
/**
 * TL, TR, BR, BL as captured, in full-resolution source pixels.
 */
points: [[number, number], [number, number], [number, number], [number, number]], origin: CornerOrigin, };

/**
 * How corners moved by hand are fitted to the edges found.
 */
export type CornersFit = { "type": "free" } | { "type": "snap", tolerance: number, } | { "type": "next", outward: boolean, };

/**
 * What the hand moved, which the fit holds on to.
 */
export type CornersHold = { "type": "corner", corner: number, } | { "type": "side", side: number, };

/**
 * A crop rectangle, normalised to the straightened frame: `x` and `y` are
 * its top-left corner, `w` and `h` its size, all in 0–1.
 */
export type Crop = { x: number, y: number, w: number, h: number, };

/**
 * What a crop drawn by hand holds on to as it is fitted inside the
 * picture at its aspect (FR-GEO-02, crop mode).
 */
export type CropHold = { "type": "centre" } | { "type": "size" } | { "type": "side", side: CropSide, at: number, } | { "type": "point", at: [number, number], };

/**
 * A side of a crop box, as the frame view shows it.
 */
export type CropSide = "left" | "right" | "top" | "bottom";

/**
 * Where the files go (FR-EXP-10).
 */
export type Destination = "beside" | "folder";

export type Direction = "increase" | "decrease";

/**
 * A document to save, with its content: the core's, when the shell writes it.
 */
export type Doc = { "type": "library", file: LibraryFile, } | { "type": "customStocks", file: StocksFile, } | { "type": "setups", file: SetupsFile, } | { "type": "recipes", file: RecipesFile, } | { "type": "exportPresets", file: ExportPresetsFile, } | { "type": "preferences", file: PreferencesFile, } | { "type": "keyMap", file: KeyMapFile, } | { "type": "scan", folder: string, file: ScanFile, } | { "type": "variant", folder: string, scan: ScanId, variant: Variant, };

/**
 * Which document a [`Doc`] is.
 */
export type DocRef = { "type": "library" } | { "type": "customStocks" } | { "type": "setups" } | { "type": "recipes" } | { "type": "exportPresets" } | { "type": "preferences" } | { "type": "keyMap" } | { "type": "scan", scan: ScanId, } | { "type": "variant", scan: ScanId, variant: VariantId, };

/**
 * Settings set aside in a scan's folder by start over (FR-DATA-08),
 * `<.halid>.<name>` beside its own.
 */
export type EarlierSettings = { 
/**
 * "previous", "previous-2", "damaged"…
 */
name: string, 
/**
 * What they are, read without changing anything: every file of them.
 */
settings: FolderSettings, };

/**
 * A side effect for the shell to carry out.
 */
export type Effect = { "type": "write", doc: DocRef, } | { "type": "dropPreviews", scan: ScanId, folder: string, files: Array<string>, } | { "type": "deleteVariant", folder: string, scan: ScanId, variant: VariantId, } | { "type": "readScan", scan: ScanId, folder: string, unreadable: StateProblem | null, } | { "type": "lookFor", folders: Array<ScanToLoad>, } | { "type": "checkDestination", folder: string, } | { "type": "saveAll" } | { "type": "keepThumbs", scans: Array<ScanId>, } | { "type": "analyse", scan: ScanId, variant: VariantId, rev: number, source: Source, look: VariantLook, frames: Array<AnalyseFrame>, } | { "type": "render", scan: ScanId, variant: VariantId, source: Source, look: VariantLook, lab: LabConfig, frames: Array<RenderFrame>, } | { "type": "frameFiles", scan: ScanId, folder: string, frames: Array<ScanFrame>, } | { "type": "checkFlats", flats: Array<string>, } | { "type": "findFlats", flats: Array<FlatBeside>, } | { "type": "checkImportFlat", flat: string, folder: string, rev: number, } | { "type": "readFolder", path: string, rev: number, files: Array<string>, } | { "type": "stopReadingFolder" } | { "type": "checkFlat", flat: string, folder: string | null, } | { "type": "writeKeyMap", path: string, overrides: Array<KeyOverride>, } | { "type": "readKeyMap", path: string, } | { "type": "sampleNeutral", job: SampleJob, region: Crop, apply: boolean, } | { "type": "sampleBase", job: SampleJob, region: Crop, apply: boolean, } | { "type": "readRelink", scan: ScanId, chosen: string, others: Array<ScanToLoad>, } | { "type": "checkFolders", folders: Array<FolderToCheck>, } | { "type": "saveAgain", scans: Array<ScanId>, } | { "type": "listFolder", path: string, } | { "type": "peekEarlier", scan: ScanId, folder: string, name: string, } | { "type": "bringBack", scan: ScanId, folder: string, name: string, } | { "type": "swapBack", folder: string, own: string | null, name: string, } | { "type": "readImport", path: string, target: ImportTarget, setup: SetupDraft | null, recipe: string | null, scanDate: IsoDate | null, settings: SettingsChoice | null, } | { "type": "startOver", scan: ScanId, folder: string, } | { "type": "readCamera", raw: string, } | { "type": "readEarlier", folder: string, } | { "type": "setAside", folder: string, name: string, } | { "type": "showFolder", rev: number, } | { "type": "export", job: ExportJob, } | { "type": "cancelExport", job: number, };

export type Event = { "type": "library", rolls: Array<RollEntry>, offline: Array<ScanId>, unreadable: Array<UnreadableScan>, customStocks: Array<Stock>, setups: Array<SetupView>, flats: Array<FlatCheck>, } | { "type": "rollsChanged", rolls: Array<RollEntry>, } | { "type": "rollsRemoved", rolls: Array<RollId>, } | { "type": "scanStatus", scan: ScanId, offline: boolean, } | { "type": "scanUnreadable", scan: ScanId, problem: StateProblem | null, } | { "type": "customStocks", stocks: Array<Stock>, } | { "type": "setups", setups: Array<SetupView>, } | { "type": "recipes", recipes: Array<Recipe>, byStock: { [key in string]: string }, } | { "type": "exportPresets", presets: Array<ExportPreset>, changed: boolean, } | { "type": "flats", flats: Array<FlatCheck>, } | { "type": "preferences", preferences: Preferences, controls: { [key in Control]?: ControlValue }, } | { "type": "importProgress", scan: ScanId, total: number, read: number, detected: number, rendered: number, failed: Array<string>, check: Array<FrameId>, done: boolean, } | { "type": "folderReading", reading: FolderReading | null, } | { "type": "folderListed", listing: FolderListing | null, } | { "type": "import", import: ImportView, } | { "type": "libraryView", view: LibraryView, } | { "type": "scanOpened", snapshot: ScanSnapshot, } | { "type": "scanClosed" } | { "type": "framesChanged", frames: Array<FrameView>, } | { "type": "variantChanged", variant: VariantView, } | { "type": "frameRendered", frame: FrameId, rev: number, stats: RenderStats, } | { "type": "saveFailed", doc: DocRef, problem: SaveProblem, } | { "type": "variantNotDeleted", scan: ScanId, variant: VariantId, problem: SaveProblem, } | { "type": "scanKeptAt", scan: ScanId, at: string | null, } | { "type": "restored", files: Array<string>, } | { "type": "suggested", suggestion: Suggestion, } | { "type": "taught", frame: number, frames: number, } | { "type": "previewMode", mode: PreviewMode, } | { "type": "clipboard", copied: Copied, } | { "type": "keyMap", overrides: Array<KeyOverride>, } | { "type": "exports", jobs: Array<JobView>, } | { "type": "frameExported", job: number, frame: FrameId, outcome: FrameOutcome, };

/**
 * A scan folder's own state, found when it is imported: it keeps its scan
 * ID, frames and variants, and joins its own roll, which comes back if the
 * library doesn't have it (FR-LIB-12).
 */
export type ExistingScan = { file: ScanFile, variants: Array<Variant>, };

/**
 * What stops an export, and the way on.
 */
export type ExportBlock = { "type": "offline" } | { "type": "notAnalysed" } | { "type": "template", error: TemplateError, } | { "type": "noFolder" } | { "type": "notWritable", folder: string, };

/**
 * Why a frame couldn't be exported (NFR-REL-03), for the UI to word. What
 * the system said, if anything, is in the log (FR-HELP-04).
 */
export type ExportFailure = { "type": "rawGone", file: string, } | { "type": "unreadable", file: string, problem: FileProblem, } | { "type": "notWritten", problem: FileProblem, } | { "type": "internal" };

/**
 * The file format (FR-EXP-01).
 */
export type ExportFormat = "tiff16" | "jpeg";

/**
 * A frame to export: what renders it, and its file name (folders and
 * extension included) in the destination.
 */
export type ExportFrame = { render: RenderFrame, name: string, };

/**
 * What the shell writes for a job (§9.5): what renders each frame, its
 * name, where it goes and how.
 */
export type ExportJob = { job: number, source: Source, look: VariantLook, lab: LabConfig, 
/**
 * The folder the files go in; made when it isn't there.
 */
destination: string, output: OutputSpec, ifExists: IfExists, 
/**
 * The roll's details, which the files carry with the scanning camera's
 * (FR-EXP-07); none when the settings leave the metadata out.
 */
roll: RollMeta | null, frames: Array<ExportFrame>, };

/**
 * What the dialog says beside its offers.
 */
export type ExportNote = "noneAccepted";

/**
 * One of the export's choices (FR-LAB-12).
 */
export type ExportOffer = { "type": "accepted" } | { "type": "all" } | { "type": "frame", frame: FrameId, } | { "type": "frames", frames: Array<FrameId>, };

/**
 * What exporting a variant, or one of its frames, would do (`plan_export`).
 */
export type ExportPlan = { roll: RollId, scan: ScanId, 
/**
 * The scan's number in its roll.
 */
scanNumber: number, variant: VariantId, variantName: string, 
/**
 * Whether it is the roll's pick (FR-VER-03).
 */
pick: boolean, scope: ExportScope, 
/**
 * The frames by state, as frame numbers, in order.
 */
accepted: Array<number>, corrected: Array<number>, auto: Array<number>, skipped: Array<number>, 
/**
 * The offers in order: the first is the main one. None when there's
 * nothing to export.
 */
offers: Array<Offer>, note: ExportNote | null, 
/**
 * The settings it uses, and whether its files are greyscale (B&W).
 */
settings: ExportSettings, greyscale: boolean, 
/**
 * Where the files go, once known: none while no folder is chosen.
 */
destination: string | null, 
/**
 * The main offer's file names, in order (folders and extension
 * included), when the template works.
 */
names: Array<string>, 
/**
 * The first of them, as the file name field shows it: each token's
 * value, and the name or what's wrong with the template. None for a
 * scan without frames.
 */
preview: NamePreview | null, blocked: ExportBlock | null, };

/**
 * A named set of every export setting (FR-EXP-08). Choosing one sets
 * them all; a setting changed afterwards leaves the preset as it was.
 */
export type ExportPreset = { 
/**
 * Unique among the presets.
 */
name: string, settings: ExportSettings, };

/**
 * `export-presets.json` in the app config directory (FR-EXP-08).
 */
export type ExportPresetsFile = { schemaVersion: number, presets: Array<ExportPreset>, };

/**
 * What an export covers (FR-EXP-03): the whole roll, one frame, or
 * several (the selection, FR-ROLL-03).
 */
export type ExportScope = { "type": "roll" } | { "type": "frame", frame: FrameId, } | { "type": "frames", frames: Array<FrameId>, };

/**
 * The export settings. A field `preferences.json` leaves out keeps its
 * default.
 */
export type ExportSettings = { format: ExportFormat, 
/**
 * A TIFF's.
 */
compression: TiffCompression, 
/**
 * A JPEG's, from 1 to 100.
 */
quality: number, space: OutputSpace, size: ExportSize, 
/**
 * In pixels, with [`ExportSize::LongEdge`].
 */
longEdge: number, 
/**
 * Whether the files carry the roll's details and the scanning
 * camera's (FR-EXP-07).
 */
metadata: boolean, destination: Destination, 
/**
 * With [`Destination::Folder`]; none until one is chosen.
 */
folder: string | null, 
/**
 * The file name template. It keeps what is typed; its errors are
 * reported where it's used.
 */
template: string, ifExists: IfExists, };

/**
 * The output size (FR-EXP-06).
 */
export type ExportSize = "full" | "longEdge";

/**
 * What the scanning camera let in for a capture, as its EXIF records it:
 * the settings an import compares across a roll's frames (FR-IMP-10). An
 * export copies the exact rationals instead ([`ScanExif`]).
 */
export type Exposure = { 
/**
 * The exposure time, in seconds.
 */
time: number, 
/**
 * The f-number; none when the lens doesn't tell the camera, as a
 * manual or adapted one doesn't.
 */
aperture: number | null, 
/**
 * The ISO speed, when recorded.
 */
iso: number | null, };

/**
 * The least and most of each setting the frames of a folder were exposed
 * at (FR-IMP-10), the flat-field left out: the f-number and the ISO speed
 * when the files record them.
 */
export type ExposureRange = { 
/**
 * Seconds.
 */
time: Span, aperture: Span | null, iso: Span | null, };

/**
 * The facts the shell reports: results of file I/O and background work.
 */
export type Fact = { "type": "started" } | { "type": "scanLoaded", scan: ScanId, file: ScanFile, variants: Array<Variant>, files: Array<RawFile>, keptAt: string | null, } | { "type": "scanUnavailable", scan: ScanId, } | { "type": "lookedFor", gone: Array<ScanId>, } | { "type": "foldersChecked", folders: Array<FolderCheck>, } | { "type": "scanUnreadable", scan: ScanId, problem: StateProblem, } | { "type": "relink", scan: ScanId, chosen: FoundFolder, others: Array<FoundScan>, } | { "type": "folderFound", path: string, files: Array<string>, settings: FolderSettings | null, beside: Array<Neighbour>, } | { "type": "folderProgress", rev: number, read: number, } | { "type": "folderRead", rev: number, files: Array<RawGlance>, } | { "type": "import" } & FolderImport | { "type": "rendered", scan: ScanId, variant: VariantId, frame: FrameId, rev: number, stats: RenderStats, capture: [number, number], } | { "type": "saveFailed", doc: DocRef, problem: SaveProblem, } | { "type": "variantNotDeleted", scan: ScanId, variant: VariantId, problem: SaveProblem, } | { "type": "keptAt", scan: ScanId, at: string | null, } | { "type": "savedAll" } | { "type": "restored", files: Array<string>, } | { "type": "startingOver", scan: ScanId, files: Array<RawFile>, } | { "type": "flatChecked", check: FlatReport, } | { "type": "keyMapWritten", path: string, problem: FileProblem | null, } | { "type": "keyMapRead", overrides: Array<KeyOverride>, problem: StateProblem | null, } | { "type": "sampleFailed", scan: ScanId, file: string, problem: SampleProblem, } | { "type": "cameraRead", camera: string | null, } | { "type": "earlierRead", earlier: Array<EarlierSettings>, } | { "type": "setAside", folder: string, problem: FileProblem | null, } | { "type": "earlierPeeked", scan: ScanId, name: string, settings: FolderSettings | null, files: Array<string>, } | { "type": "broughtBack", scan: ScanId, name: string, path: string, files: Array<RawFile>, state: FolderState, setAside: string | null, keptAt: string | null, restored: Array<string>, } | { "type": "notBroughtBack", folder: string, problem: FileProblem, } | { "type": "analysed", scan: ScanId, variant: VariantId, rev: number, base: [number, number, number] | null, 
/**
 * Each frame's scan exposure, in stops from the roll's, where it
 * differs (FR-CONV-02): what its base follows.
 */
exposure: { [key in FrameId]: number }, roll: Levels | null, blanks: Array<FoundBlank>, } | { "type": "frameRead", scan: ScanId, frame: FrameId, problem: FileProblem | null, } | { "type": "renderFailed", scan: ScanId, variant: VariantId, frame: FrameId, rev: number, problem: FileProblem, } | { "type": "analysisFailed", scan: ScanId, variant: VariantId, rev: number, problem: AnalysisProblem, } | { "type": "frameDetected", scan: ScanId, variant: VariantId, rev: number, frame: FrameId, corners: Corners | null, edges: [Array<[[number, number], [number, number]]>, Array<[[number, number], [number, number]]>, Array<[[number, number], [number, number]]>, Array<[[number, number], [number, number]]>], } | { "type": "neutralSampled", scan: ScanId, variant: VariantId, frame: FrameId, n: [number, number, number], apply: boolean, } | { "type": "baseSampled", scan: ScanId, variant: VariantId, frame: FrameId, on: Surface, base: [number, number, number] | null, apply: boolean, } | { "type": "flatsChecked", flats: Array<FlatCheck>, } | { "type": "flatsBeside", flats: Array<FlatBeside>, } | { "type": "importFlatChecked", rev: number, check: FlatReport, } | { "type": "destinationChecked", folder: string, writable: boolean, } | { "type": "exportFrameStarted", job: number, frame: FrameId, } | { "type": "exportFrameEnded", job: number, frame: FrameId, outcome: FrameOutcome, };

export type FailedFrame = { number: number, name: string, reason: ExportFailure, };

/**
 * What went wrong with a file (NFR-REL-03), for the UI to word. What the
 * system said is in the log (FR-HELP-04).
 */
export type FileProblem = "notFound" | "noPermission" | "diskFull" | "readOnly" | "notRaw" | "other";

/**
 * The film a format is shot on.
 */
export type FilmSize = "35mm" | "120";

export type FilmType = "c41" | "bw";

export type FilterValues = { 
/**
 * A to Z by name.
 */
stocks: Array<StockValue>, 
/**
 * A to Z.
 */
cameras: Array<string>, 
/**
 * Newest first.
 */
years: Array<number>, };

/**
 * One chosen option per filter; a filter left at `None` doesn't narrow the
 * list.
 */
export type Filters = { process: Process | null, 
/**
 * The film the roll was shot on.
 */
format: FilmSize | null, status: Status | null, 
/**
 * A stock ID.
 */
stock: string | null, 
/**
 * A camera, as the library's rolls name it whatever their case, accents
 * or spaces at the ends.
 */
camera: string | null, 
/**
 * The year of the first shot date.
 */
year: number | null, };

/**
 * The black and white points set by hand (FR-ADJ-03, Edit's Levels tab):
 * density offsets per channel (R, G, B) added to the frame's Lo and Hi.
 */
export type FineTune = { black: [number, number, number], white: [number, number, number], 
/**
 * The three channels move together.
 */
linked: boolean, };

/**
 * A scan's flat-field file as its setup names it, and where it would be
 * beside the scan's RAW files, by the same name.
 */
export type FlatBeside = { scan: ScanId, flat: string, beside: string, };

/**
 * A flat-field file and its state.
 */
export type FlatCheck = { flat: string, state: FlatState, };

/**
 * Where an import's flat-field comes from.
 */
export type FlatChoice = "suggested" | "file" | "none";

export type FlatFrom = "folder" | "setup";

/**
 * An import's flat-field as the shell checked it against the folder's
 * frames (FR-LENS-03).
 */
export type FlatReport = { "type": "checked", warnings: Array<FlatWarning>, peak: number, camera: string | null, } | { "type": "refused", error: CommandError, };

/**
 * A flat-field file as the shell found it (FR-LENS-03).
 */
export type FlatState = { "type": "found" } | { "type": "ok" } | { "type": "warned", warnings: Array<FlatWarning>, } | { "type": "missing" };

/**
 * FR-LENS-03 warnings. They never block conversion.
 */
export type FlatWarning = { "type": "clipped", fraction: number, } | { "type": "underexposed", brightest: number, } | { "type": "cameraMismatch", flat: string, roll: string, } | { "type": "orientationMismatch", flat: [number, number], roll: [number, number], } | { "type": "sizeMismatch", flat: [number, number], roll: [number, number], };

/**
 * Whether a scan's folder is there.
 */
export type FolderCheck = { scan: ScanId, 
/**
 * The folder looked at: one the scan has left since, relinked, says
 * nothing of it.
 */
folder: string, there: boolean, 
/**
 * The scan whose saved state the folder holds, for a scan the core has
 * read whose folder is there: another scan's means it isn't this
 * scan's folder any more (FR-LIB-11). `None` when it holds none, it
 * can't be read, or it wasn't read.
 */
holds: ScanId | null, 
/**
 * The RAW files in it now, for a scan the core has read whose folder
 * is there: what its frames are matched to again (FR-DATA-07). `None`
 * when they weren't listed.
 */
files: Array<RawFile> | null, };

/**
 * A folder to import (FR-IMP-01), as the shell found it.
 */
export type FolderImport = { path: string, 
/**
 * Its RAW files, in any order: the core puts them in frame order
 * (FR-IMP-01). The setup's flat-field is among them if it is in the
 * folder, and the core leaves it out of the frames.
 */
files: Array<RawFile>, target: ImportTarget, setup: SetupDraft | null, 
/**
 * The recipe a new scan's first variant starts with, by name (FR-ADJ-06).
 */
recipe: string | null, scanDate: IsoDate | null, 
/**
 * The state the folder already carries.
 */
state: FolderState, 
/**
 * What to do with it, as the person chose (FR-IMP-09). None: the
 * folder had none when it was listed.
 */
settings: SettingsChoice | null, 
/**
 * The settings the folder has, read without changing anything, when
 * the person chose to start over: they're set aside before the folder
 * is imported as new ([`Effect::SetAside`]), and `state` is fresh.
 */
aside: FolderSettings | null, };

/**
 * A folder about to be imported, summed up from what the shell read of it
 * (FR-IMP-02, [`crate::folder`]).
 */
export type FolderListing = { path: string, 
/**
 * The RAW files, in frame order (FR-IMP-01), the flat-field included.
 */
files: Array<string>, 
/**
 * The camera that made them, when their metadata names one.
 */
camera: string | null, 
/**
 * The first and last capture time, when the files record them.
 */
captured: CaptureWindow | null, 
/**
 * The scan date it suggests (FR-LIB-05): its first capture's day.
 */
scanDate: IsoDate | null, 
/**
 * A file that looks like a flat-field (even and featureless): offered
 * as the scan's flat, and left out of the frames if chosen (FR-IMP-06).
 */
flatField: string | null, 
/**
 * The exposures the frames span, when the scanning camera exposed them
 * differently (FR-IMP-10): each frame's base follows its own only as
 * well as the camera's nominal settings (§8, stage 4). `None` when they
 * share one, or don't record it.
 */
variedExposure: ExposureRange | null, 
/**
 * The settings the folder already has, read without changing anything,
 * and what importing it asks (FR-IMP-09); none when it has none.
 */
settings: FoundSettings | null, 
/**
 * The answers its settings take ([`FoundSettings::answers`]), the main
 * one first: none when it has none, or when they can't be imported nor
 * moved.
 */
answers: Array<SettingsAnswer>, 
/**
 * What starting over sets its settings aside as, `<.halid>.<name>`
 * beside its RAW files ([`FoundSettings::set_aside_as`]); none when
 * they can't be.
 */
setAsideAs: string | null, 
/**
 * The folders beside it, its own among them, to step through
 * (FR-IMP-01): its parent's folders that hold RAW files, by name.
 */
beside: Array<Neighbour>, };

/**
 * A folder to import while its RAW files are read (FR-IMP-01).
 */
export type FolderReading = { path: string, 
/**
 * How many RAW files it holds, and how many of them have been read.
 */
files: number, read: number, };

/**
 * The settings a folder to import already has, as the shell read them
 * (FR-LIB-12): the core makes them [`FoundSettings`].
 */
export type FolderSettings = { "type": "saved", scan: ScanBrief, saved: number | null, } | { "type": "unreadable", problem: StateProblem, };

/**
 * What a folder holds of its own saved state (FR-LIB-12, NFR-REL-02).
 */
export type FolderState = { "type": "fresh" } | { "type": "saved", scan: ExistingScan, } | { "type": "unreadable", problem: StateProblem, };

/**
 * A scan's folder to look for.
 */
export type FolderToCheck = { scan: ScanId, folder: string, 
/**
 * A scan the core has read: its frames, which the RAW files in its
 * folder are matched to. None for one it hasn't.
 */
frames: Array<ScanFrame> | null, };

/**
 * Stored as `"35mm"`, `"half-frame"`, `"6x4.5"`, `"6x6"`, `"6x7"`, `"6x9"`,
 * or `{"other": n}` with the frames per strip.
 */
export type Format = "35mm" | "half-frame" | "6x4.5" | "6x6" | "6x7" | "6x9" | { "other": number };

/**
 * A film format and what follows from it (FR-LIB-04, §5.1).
 */
export type FormatInfo = { format: Format, framesPerStrip: number, filmSize: FilmSize | null, 
/**
 * Width over height of a frame as it lies in a horizontal strip.
 */
aspect: number | null, sprockets: boolean, };

/**
 * What an analysis found of a frame it was to decide the skip of.
 */
export type FoundBlank = { frame: FrameId, 
/**
 * `None`: not blank.
 */
blank: Blank | null, };

/**
 * A folder as the shell found it for a relink: its RAW files in frame
 * order, and the state it carries, if any.
 */
export type FoundFolder = { path: string, files: Array<RawFile>, state: FolderState, };

/**
 * Where another offline scan would be, and what's there.
 */
export type FoundScan = { scan: ScanId, folder: FoundFolder, };

/**
 * The settings a folder to import already has, and so what importing it
 * asks (FR-IMP-09): the core's reading of [`FolderSettings`] against the
 * library.
 */
export type FoundSettings = { "type": "saved", scan: ScanBrief, saved: number | null, } | { "type": "inLibrary", roll: RollId, scan: ScanId, } | { "type": "damaged", problem: StateProblem, } | { "type": "blocked", problem: StateProblem, };

/**
 * One frame's settings in a variant (§9.6 `frames`).
 */
export type FrameEdit = { state: FrameState, lab: LabCorrection, 
/**
 * The frame's levels (FR-LVL-03): `None` is Auto, from the whole roll
 * or from this frame as the variant's levels mode says (FR-LVL-02);
 * `Some` is Locked at these.
 */
levels: Levels | null, 
/**
 * Black and white points set by hand, on top of the levels (FR-ADJ-03).
 */
fineTune: FineTune, geometry: Geometry, skipBy: SkipBy, };

/**
 * A frame, unique within its scan: `f` and its 1-based file-order
 * index, zero-padded to 3 digits (`f012`).
 */
export type FrameId = string;

/**
 * Where a frame's overlays sit in the images the UI shows (§9.4 views), in
 * normalised 0–1 coordinates of each image.
 */
export type FrameLayout = { 
/**
 * The capture view (the RAW as captured): its size in full-resolution
 * pixels.
 */
captureSize: [number, number], 
/**
 * The frame's corners in the capture view, TL, TR, BR, BL.
 */
corners: [[number, number], [number, number], [number, number], [number, number]], 
/**
 * Where the base eyedropper starts (FR-CONV-03), in the capture view:
 * on the film's edge above the frame.
 */
baseProbe: Crop, 
/**
 * Where detection found the frame, in the capture view: what "Detect
 * frame again" goes back to. None before detection has run, or when it
 * found no film.
 */
detected: [[number, number], [number, number], [number, number], [number, number]] | null, 
/**
 * The lines detection found on the capture that could be the frame's
 * sides, in the capture view, per side (top, right, bottom, left): what
 * corners moved by hand are fitted to (FR-GEO-09). Empty before
 * detection has run.
 */
edges: [Array<[[number, number], [number, number]]>, Array<[[number, number], [number, number]]>, Array<[[number, number], [number, number]]>, Array<[[number, number], [number, number]]>], 
/**
 * The frame view (the straightened frame, uncropped, turned and
 * flipped as the output is): its size in full-resolution pixels.
 */
frameSize: [number, number], 
/**
 * The crop, in the frame view.
 */
crop: Crop, 
/**
 * The picture's outline in the frame view, TL, TR, BR, BL of the frame
 * as straightened: a crop stays inside it.
 */
picture: [[number, number], [number, number], [number, number], [number, number]], 
/**
 * The output's size in full-resolution pixels.
 */
outputSize: [number, number], 
/**
 * How the frame view is turned and flipped: the frame's quarter turns,
 * and its flip on top of its scan's mirror.
 */
turn: ViewTurn, };

/**
 * How a frame's export ended, as the shell reports it.
 */
export type FrameOutcome = { "type": "written", path: string, renamed: boolean, } | { "type": "replaced", path: string, } | { "type": "skipped", path: string, } | { "type": "failed", reason: ExportFailure, } | { "type": "cancelled" };

/**
 * Why a frame shows no picture (NFR-REL-03), for the UI to word.
 */
export type FrameProblem = { "type": "unreadable", problem: FileProblem, } | { "type": "notRendered", problem: FileProblem, };

export type FrameState = "auto" | "corrected" | "accepted" | "skipped";

/**
 * One frame of the open scan, as the UI shows it.
 */
export type FrameView = { id: FrameId, 
/**
 * Frame number in file order, from 1.
 */
index: number, file: string, edit: FrameEdit, 
/**
 * Its Lab steps as the user reads them: `edit.lab` in their step
 * convention (FR-LAB-05), for readouts. The edit itself is in print
 * density.
 */
steps: LabCorrection, 
/**
 * Bumped on every change, so previews and memoised tiles know when to
 * update (§9.4).
 */
rev: number, canUndo: boolean, canRedo: boolean, 
/**
 * From the latest render, when there has been one.
 */
stats: RenderStats | null, 
/**
 * Where its overlays sit in the views the UI shows (crop mode, the
 * corners), once a render has said how big its capture is.
 */
layout: FrameLayout | null, 
/**
 * Its stage 5 density, as a digest: GPU previews fetch the density
 * again when it changes (§9.4).
 */
density: string, 
/**
 * Its settings as the registry reads them, by control.
 */
controls: { [key in Control]?: ControlValue }, 
/**
 * Its RAW file isn't in the folder any more, nor found under another
 * name: the frame keeps its settings (FR-DATA-07).
 */
missing: boolean, 
/**
 * Why it shows no picture, if it doesn't (NFR-REL-03).
 */
problem: FrameProblem | null, };

/**
 * Per-frame geometry, as stored in a variant file (§9.6).
 */
export type Geometry = { 
/**
 * Where the frame lies on the capture (FR-GEO-01). `None` until it has
 * been detected or placed: the whole capture.
 */
corners: Corners | null, 
/**
 * Rectify the frame from its corners (FR-LENS-04).
 */
perspective: Perspective, 
/**
 * Degrees, clockwise positive, ±10 (FR-GEO-04), in the frame's own
 * orientation: before the flip, so a flip mirrors the frame and never
 * tilts it. On a flipped output it shows the other way
 * ([`Self::shown_straighten`]).
 */
straighten: number, 
/**
 * The crop in the straightened frame (FR-GEO-02). `None`: the largest
 * one at the format's aspect.
 */
crop: Crop | null, 
/**
 * Quarter turns clockwise (FR-GEO-03), before the flip, like
 * `straighten`: on a flipped output they show the other way
 * ([`Self::shown_turns`]). Any integer; taken mod 4.
 */
rotate90: number, 
/**
 * Horizontal flip (FR-GEO-03), applied after `rotate90`: it mirrors
 * the output left to right as it is shown, portrait or landscape. On a
 * mirrored scan ([`ScanOptics::mirrored`]) it undoes the scan's flip.
 */
flip: boolean, 
/**
 * Its corners, placed by hand, teach the run of its roll they lie in
 * the frame's size: detection places the frames of the run it isn't
 * sure of by them (FR-GEO-11). One frame of a variant at most; left
 * out when off.
 */
teaches?: boolean, };

/**
 * A GPU self-test patch: its density and its look, in the renderer's
 * formats (`halid_core::gpu`).
 */
export type GpuPatch = { density: Array<number>, look: Array<number>, };

/**
 * What the UI found out about the GPU (FR-VIEW-05, §9.4).
 */
export type GpuReport = { "type": "unavailable", reason: string, } | { "type": "selfTest", renderer: string, ms: number, c41: Array<number>, bw: Array<number>, } | { "type": "lost" };

/**
 * The GPU as the core knows it (FR-VIEW-05).
 */
export type GpuStatus = { "type": "untested" } | { "type": "unavailable", reason: string, } | { "type": "tested", renderer: string, ms: number, mean: number, max: number, passed: boolean, } | { "type": "lost" };

/**
 * What happens to a file that's already there (FR-EXP-04): never
 * overwritten silently.
 */
export type IfExists = "keepBoth" | "skip" | "replace";

/**
 * What to change of an import's scan setup; what's left out stays.
 */
export type ImportPatch = { 
/**
 * Another setup, by name: the film's side follows it again, unless
 * `mirrored` says.
 */
setup?: string, flat?: FlatChoice, 
/**
 * A file picked: it becomes the flat-field.
 */
flatFile?: string, mirrored?: boolean, };

/**
 * The scan setup of the import being set up (FR-IMP-06), as its setup
 * step chose it.
 */
export type ImportSetup = { 
/**
 * The setup's name: the library's of that name, or a new one. None:
 * the last used setup's.
 */
setup: string | null, flat: FlatChoice, 
/**
 * The file "Choose another file…" picked, kept while another choice is
 * made.
 */
flatFile: string | null, 
/**
 * Whether the film faced the camera emulsion side (FR-GEO-03). None:
 * as the setup has it.
 */
mirrored: boolean | null, };

export type ImportTarget = { "type": "newRoll", meta: RollMeta, } | { "type": "existingRoll", roll: RollId, };

/**
 * The import being set up, as its steps show it: its scan setup as
 * chosen, and what follows from it and from the folder listed.
 */
export type ImportView = { chosen: ImportSetup, 
/**
 * The setup's name: the one chosen, or the last used setup's; empty
 * when the library has none yet.
 */
setup: string, 
/**
 * What a new setup is called when none is typed: after the camera the
 * folder's files name, "Nikon Z 6II setup", or else "Scan setup".
 */
newName: string, 
/**
 * The library's setup of that name as the scan will have it, with the
 * flat-field and the side chosen: what its frames are corrected with
 * (FR-LENS-02). None for a new setup's name.
 */
copy: ScanSetup | null, 
/**
 * The flat-field it suggests (FR-IMP-06): the folder's own, when one
 * of its files looks like one (FR-IMP-02), or else the setup's.
 */
suggested: SuggestedFlat | null, 
/**
 * The flat-field it will use, as chosen.
 */
flat: string | null, 
/**
 * Whether its frames come out flipped back (FR-GEO-03): as chosen, or
 * as the setup's do.
 */
mirrored: boolean, 
/**
 * The files it makes frames of, in frame order: the folder's RAW
 * files but the flat-field it uses, which is no frame.
 */
frames: Array<string>, 
/**
 * The flat-field it uses, checked against the folder, once the shell
 * has ([`Command::CheckImportFlat`]).
 */
check: FlatReport | null, };

/**
 * What the core starts from: the files the shell read at start-up.
 */
export type Init = { library: LibraryFile, customStocks: Array<Stock>, setups: Array<ScanSetup>, 
/**
 * The recipes, and the one last used with each stock (FR-ADJ-06).
 */
recipes: Array<Recipe>, recipeByStock: { [key in string]: string }, 
/**
 * The export presets (FR-EXP-08).
 */
exportPresets: Array<ExportPreset>, preferences: Preferences, 
/**
 * The user's key map changes (FR-KEY-06).
 */
keymap: Array<KeyOverride>, };

/**
 * One input to the core: a command, or a fact from the shell.
 */
export type Input = { "kind": "command", "input": Command } | { "kind": "fact", "input": Fact };

/**
 * A valid proleptic Gregorian date. Orders chronologically.
 */
export type IsoDate = string;

/**
 * A local date and time to the second, as cameras record capture times
 * (EXIF `DateTimeOriginal` has no time zone). Stored as
 * `YYYY-MM-DDTHH:MM:SS`; orders chronologically.
 */
export type IsoDateTime = string;

/**
 * A job as the queue shows it.
 */
export type JobState = { "type": "running" } | { "type": "waiting", place: number, } | { "type": "done" } | { "type": "cancelled" };

/**
 * What a job is of, taken when it starts: the queue's titles.
 */
export type JobTitle = { roll: RollId, rollName: string, scanNumber: number, variantName: string, destination: string, settings: ExportSettings, greyscale: boolean, };

/**
 * A job in the `exports` event (FR-EXP-05).
 */
export type JobView = { job: number, title: JobTitle, state: JobState, 
/**
 * Whether its turn came: a job cancelled while it waited never started.
 */
started: boolean, total: number, 
/**
 * Frames finished, whatever their outcome.
 */
finished: number, 
/**
 * The frames being written now, in order.
 */
writing: Array<Writing>, 
/**
 * Files written: new ones, and of them, those numbered beside one
 * that was there (kept both) and those put in its place (replaced).
 */
written: number, keptBoth: number, replaced: number, skipped: number, cancelled: number, failed: Array<FailedFrame>, };

export type JsonValue = number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null;

/**
 * `keymap.json`: the user's overrides, in the config directory
 * (FR-DATA-06), and a key map exported or imported.
 */
export type KeyMapFile = { schemaVersion: number, overrides: Array<KeyOverride>, };

/**
 * One action of a preset bound to other keys: an action is a command, its
 * arguments, and the scope its keys work in.
 */
export type KeyOverride = { preset: KeyPreset, scope: string, command: string, args?: JsonValue, 
/**
 * The keys, in the key map's notation (`"Ctrl+Shift+E"`, `"g g"`).
 */
keys: Array<string>, };

/**
 * The built-in key presets (FR-KEY-02, §7.2, §7.3).
 */
export type KeyPreset = "letters" | "numpad";

/**
 * What a step is worth in the render (FR-LAB-04, §5.2): a user
 * preference (FR-DATA-06), not per-roll state. D and C/M/Y steps are
 * print density at mid-grey, so a step looks the same on every roll.
 */
export type LabConfig = { 
/**
 * Print density per D step at mid-grey, `s_D` (default 0.05 ≈ ⅙ stop).
 */
stepDensity: number, 
/**
 * Print density per C/M/Y step at mid-grey, in its channel, `s_col`
 * (default 0.02, CC2).
 */
stepColor: number, 
/**
 * Contrast factor per K step: the print curve's slope at mid-grey
 * (default ×1.05).
 */
stepContrast: number, 
/**
 * Saturation per S step, `s_S` (default 0.025, so −40 is greyscale).
 */
stepSaturation: number, };

/**
 * One of the six Lab-mode controls.
 */
export type LabControl = "d" | "c" | "m" | "y" | "k" | "s";

/**
 * Integer step offsets from the auto result. Step 0 means "as
 * auto-corrected".
 */
export type LabCorrection = { d: number, c: number, m: number, y: number, k: number, 
/**
 * Saturation (§5.2). Files from before it have none: 0.
 */
s: number, };

/**
 * Per-channel black (`lo`) and white (`hi`) points in negative density.
 *
 * Always three: B&W rolls store their single channel's value in all three
 * slots, keeping one schema.
 */
export type Levels = { lo: [number, number, number], hi: [number, number, number], };

export type LevelsMode = "roll" | "frame";

export type LevelsSettings = { mode: LevelsMode, clipLow: number, clipHigh: number, 
/**
 * Last computed roll-wide levels.
 */
roll: Levels | null, };

/**
 * `library.json` in the app data directory (FR-LIB-02).
 */
export type LibraryFile = { schemaVersion: number, rolls: Array<RollEntry>, 
/**
 * Flat-field files "Locate…" found elsewhere on this computer: the
 * path a setup names, and where the file is. A scan read later that
 * names one takes its new place (FR-LIB-11).
 */
locatedFlats?: { [key in string]: string }, };

/**
 * A month of the library sorted by a date (FR-LIB-14): the next `rolls`
 * of the view are in it.
 */
export type LibraryMonth = { 
/**
 * None for the rolls without the date, which come last.
 */
month: YearMonth | null, rolls: number, };

export type LibraryQuery = { 
/**
 * Every word must appear in the roll's name, stock, camera, lens or
 * notes, ignoring case and accents.
 */
search: string, filters: Filters, sort: Sort, };

/**
 * The query's result, and the values the library holds for the filters
 * whose options come from the library.
 */
export type LibraryView = { query: LibraryQuery, 
/**
 * The matching rolls, in order.
 */
rolls: Array<RollId>, 
/**
 * Sorted by a date, the months the rolls fall under, in order
 * (FR-LIB-14): those of the date each roll is sorted by. None for the
 * sorts that aren't by a date.
 */
months: Array<LibraryMonth> | null, 
/**
 * The matching rolls whose name says their stock already, as a default
 * name does: their rows leave the stock out (FR-LIB-01).
 */
stockNamed: Array<RollId>, values: FilterValues, };

/**
 * The field that offers names.
 */
export type NameField = { "type": "camera" } | { "type": "lens", camera: string, };

/**
 * What the Export tab shows for a frame: each token's value, and the
 * name the template gives it, or what's wrong (`name_preview`, §9.3); and
 * where its scan's files would go.
 */
export type NamePreview = { tokens: Array<TokenValue>, 
/**
 * The file name, extension included, when the template works.
 */
name: string | null, error: TemplateError | null, 
/**
 * The destination (FR-EXP-10); none while "A folder…" has none.
 */
destination: string | null, 
/**
 * Whether it can be written to, once the shell has checked.
 */
writable: boolean | null, };

/**
 * A folder beside one to import, in the same parent (FR-IMP-01).
 */
export type Neighbour = { path: string, 
/**
 * How many RAW files it holds.
 */
files: number, };

/**
 * The setup a scan was made with, edited since (FR-LENS-02): what opening
 * the scan asks about. `SetScanSetup` takes the setup as it is now,
 * `KeepScanSetup` keeps the scan's copy.
 */
export type NewerSetup = { setup: string, name: string, 
/**
 * How it renders differently from the scan's copy.
 */
changes: Array<SetupChange>, };

/**
 * An offer and how many frames it writes.
 */
export type Offer = { offer: ExportOffer, count: number, };

/**
 * What a control does.
 */
export type Op = { "type": "set", value: ControlValue, } | { "type": "nudge", direction: Direction, coarse: boolean, } | { "type": "reset" };

export type Outcome = { "status": "ok", "value": Reply } | { "status": "error", "value": CommandError };

/**
 * What one input produced.
 */
export type Output = { response: Response, batch: Batch, effects: Array<Effect>, };

/**
 * Export colour spaces (FR-EXP-02).
 */
export type OutputSpace = "srgb" | "adobergb" | "prophoto";

/**
 * What an export writes (FR-EXP-01, -02, -06): the part of the settings
 * the files depend on. A job keeps the one it was started with.
 */
export type OutputSpec = { format: ExportFormat, compression: TiffCompression, quality: number, space: OutputSpace, 
/**
 * The long edge in pixels; none for full size. Never enlarged.
 */
longEdge: number | null, };

/**
 * What pasting copies, in groups (FR-ROLL-02). The crop and the corners
 * are never pasted.
 */
export type PasteGroup = "lab" | "levels" | "geometry";

/**
 * Whether a frame is rectified from its corners (FR-LENS-04).
 */
export type Perspective = "auto" | "off";

/**
 * The scan and variant that represent a roll (FR-VER-03).
 */
export type Pick = { scan: ScanId, variant: VariantId, };

export type Preferences = { 
/**
 * What a step is worth in the render (FR-LAB-04).
 */
lab: LabConfig, 
/**
 * How keys and readouts express steps: Shift's multiplier and the
 * sign conventions (FR-LAB-04, -05).
 */
steps: StepConvention, keys: KeyPreset, preview: PreviewRendering, before: BeforeShows, theme: Theme, uiScale: UiScale, 
/**
 * The export settings (§6.9).
 */
export: ExportSettings, 
/**
 * The export preset chosen last, by name (FR-EXP-08): the settings
 * may have changed since.
 */
exportPreset: string | null, 
/**
 * The first-run welcome has shown (FR-HELP-01): Help reopens it.
 */
welcomeSeen: boolean, 
/**
 * The analysis starts blank frames and fogged leader as skipped
 * (FR-LAB-19): on unless turned off.
 */
skipBlanks: boolean, 
/**
 * Corners placed by hand teach their run of the roll as they're
 * placed (FR-GEO-11): off unless turned on.
 */
teachFromPlaced: boolean, 
/**
 * Look for a newer release at start, at most once a day (NFR-DIST-02).
 * Off unless turned on: off, the app makes no requests (NFR-PRIV-01).
 */
checkUpdates: boolean, 
/**
 * The version that ran last: a newer one shows what's new in it, once
 * (NFR-DIST-02). None until a version records itself.
 */
lastVersion: string | null, };

/**
 * `preferences.json`.
 */
export type PreferencesFile = { schemaVersion: number, preferences: Preferences, };

/**
 * Where previews render (FR-VIEW-05): Edit's frame on the GPU, or JPEGs
 * from the CPU.
 */
export type PreviewMode = { gpu: boolean, 
/**
 * On the CPU though the setting asks for the GPU (Auto or GPU): the
 * header says CPU PREVIEW.
 */
fallback: boolean, status: GpuStatus, };

/**
 * How previews are rendered (FR-VIEW-05).
 */
export type PreviewRendering = "auto" | "gpu" | "cpu";

/**
 * How a stock is developed.
 */
export type Process = "c41" | "bw" | "e6" | "ecn2";

/**
 * A RAW file in a scan's folder, as the shell found it.
 */
export type RawFile = { name: string, identity: RawIdentity, };

/**
 * A RAW file in a folder to import, as the shell read it (FR-IMP-02): its
 * metadata, not its image data.
 */
export type RawGlance = { name: string, 
/**
 * The camera its metadata names, as "Nikon Z 6II".
 */
camera: string | null, 
/**
 * EXIF `DateTimeOriginal`: when it was scanned.
 */
captured: IsoDateTime | null, 
/**
 * How the scanning camera exposed it, from its EXIF; `None` when that
 * doesn't record the time.
 */
exposure: Exposure | null, 
/**
 * How far it is from an even, featureless frame, from its embedded
 * thumbnail or else its RAW data at proxy size
 * (`halid_core::flatfield::unevenness`); `None` when unknown.
 */
unevenness: number | null, };

/**
 * What tells a RAW file apart from the others, whatever it's called: its
 * size and its EXIF capture time (FR-DATA-07).
 */
export type RawIdentity = { size: number, captured: IsoDateTime | null, };

export type Recipe = { 
/**
 * Unique in the library.
 */
name: string, steps: LabCorrection, };

/**
 * A recipe's fields to change; those left out stay.
 */
export type RecipePatch = { name?: string, steps?: LabCorrection, };

/**
 * `recipes.json` in the app config directory (FR-ADJ-06).
 */
export type RecipesFile = { schemaVersion: number, recipes: Array<Recipe>, 
/**
 * The recipe last used with each stock, by the stock's ID: what an
 * import of that stock starts with.
 */
byStock: { [key in string]: string }, };

export type RemoveTarget = { "type": "roll", roll: RollId, } | { "type": "scan", scan: ScanId, };

/**
 * A frame to render, at its revision, with its settings.
 */
export type RenderFrame = { frame: FrameId, 
/**
 * Frame number in file order, from 1.
 */
index: number, file: string, rev: number, edit: FrameEdit, 
/**
 * Its rendered look ([`VariantLook::digest`]): what names its cached
 * thumbnail.
 */
look: string, };

/**
 * What a render found in a frame, computed in Rust on a subsample (§9.4):
 * the histogram, the exposure verdict's inputs and the clipping.
 */
export type RenderStats = { 
/**
 * One histogram per output channel (R, G and B, or one for B&W), over
 * the encoded output range in equal bins, the end bins excluding
 * clipped pixels.
 */
histogram: Array<Array<number>>, 
/**
 * Share of pixels clipped at black and at white, 0–1.
 */
clipLow: number, clipHigh: number, 
/**
 * Mean tone relative to middle grey, in EV.
 */
ev: number, 
/**
 * The levels the render used (stage 7), which locking a frame's
 * levels takes (FR-LVL-03). None for the negative view.
 */
levels: Levels | null, 
/**
 * Where the render put black and white: the levels in use with the
 * fine-tune on top, which Edit's levels view marks. None for the
 * negative view.
 */
points: Levels | null, 
/**
 * A histogram per channel of the frame's uncorrected density, 0 to
 * 2.2 D in equal bins: what Edit's levels view draws its points on.
 * Empty for the negative view.
 */
density: Array<Array<number>>, };

export type Reply = { "type": "done" } | { "type": "opened", newerSetup: NewerSetup | null, } | { "type": "catalog", formats: Array<FormatInfo>, stocks: Array<CatalogStock>, rawExtensions: Array<string>, controls: Array<ControlSpec>, tokens: Array<TokenSpec>, } | { "type": "rollName", name: string, 
/**
 * Its order among the rolls shot that day, when there are others.
 */
seq: number | null, } | { "type": "suggestions", names: Array<string>, } | { "type": "stock", stock: Stock, } | { "type": "flatChecked", warnings: Array<FlatWarning>, peak: number, camera: string | null, } | { "type": "scanCamera", camera: string | null, } | { "type": "imported", roll: RollId, scan: ScanId, } | { "type": "pending" } | { "type": "earlierSettings", earlier: Array<EarlierSettings>, } | { "type": "broughtBack", roll: RollId, scan: ScanId, setAside: string | null, } | { "type": "relinked", scan: ScanId, others: Array<ScanId>, wroteState: boolean, } | { "type": "neutralPicked", steps: LabCorrection, } | { "type": "baseProbed", on: Surface, base: [number, number, number] | null, } | { "type": "crop", crop: Crop, turn: ViewTurn, } | { "type": "corners", corners: [[number, number], [number, number], [number, number], [number, number]], } | { "type": "variantCreated", variant: VariantId, } | { "type": "variantRestored", scan: ScanId, variant: VariantId, } | { "type": "variantDeleted", scan: ScanId, variant: VariantId, } | { "type": "setupChanges", changes: Array<SetupChange>, } | { "type": "removal", pick: Pick | null, } | { "type": "nothing" } | { "type": "changed", frames: number, } | { "type": "gpuFixtures", c41: GpuPatch, bw: GpuPatch, } | { "type": "setup", setup: ScanSetup, } | { "type": "recipe", recipe: Recipe, } | { "type": "exportPreset", preset: ExportPreset, } | { "type": "variant", variant: VariantView, } | { "type": "namePreview", preview: NamePreview, } | { "type": "exportPlan", plan: ExportPlan, } | { "type": "exportStarted", job: number, } | { "type": "keyMap", overrides: Array<KeyOverride>, };

/**
 * The answer to one input.
 */
export type Response = { 
/**
 * The batch this input produced; the UI has caught up once it applied it.
 */
seq: number, outcome: Outcome, };

/**
 * A roll in the library. Its metadata here is the working copy: when it
 * changes while a scan is offline, it is written back to the scan's
 * `scan.json` when the folder returns (§9.6).
 */
export type RollEntry = { scans: Array<ScanEntry>, pick: Pick | null, id: RollId, 
/**
 * Defaults to the stock plus the shot date, e.g. "Portra 400 · Aug 2026"
 * (FR-LIB-06); editable.
 */
name: string, stock: Stock | null, format: Format, shot: ShotDates, 
/**
 * Order among the rolls shot on the same day, from 1.
 */
seq?: number, 
/**
 * The film camera and lens (FR-LIB-06), not the scanning camera.
 */
camera: string, lens: string, notes: string, };

/**
 * A roll: `r-` and 12 hex digits.
 */
export type RollId = string;

/**
 * A roll's metadata. The library index holds the working copy, and every
 * scan folder carries a copy in its `scan.json` (FR-LIB-12).
 */
export type RollMeta = { id: RollId, 
/**
 * Defaults to the stock plus the shot date, e.g. "Portra 400 · Aug 2026"
 * (FR-LIB-06); editable.
 */
name: string, stock: Stock | null, format: Format, shot: ShotDates, 
/**
 * Order among the rolls shot on the same day, from 1.
 */
seq?: number, 
/**
 * The film camera and lens (FR-LIB-06), not the scanning camera.
 */
camera: string, lens: string, notes: string, };

/**
 * The fields of a roll's metadata to change. A field left out stays as it
 * is; for `stock` and `seq`, `null` clears it.
 */
export type RollPatch = { name?: string, stock?: Stock | null, format?: Format, shot?: ShotDates, seq?: number | null, camera?: string, lens?: string, notes?: string, };

/**
 * A run of changes, as the UI numbers it (FR-LAB-11): a key held, or
 * pressed again quickly, or a drag. Its first change is a step to undo,
 * and each later one amends it while it is still the last change to those
 * frames, so the whole run is one step; after another change, or when its
 * first changed nothing, a run's change is a step of its own.
 */
export type RunId = number;

/**
 * A frame of the open scan to sample, with what renders it.
 */
export type SampleJob = { scan: ScanId, variant: VariantId, source: Source, look: VariantLook, lab: LabConfig, frame: RenderFrame, };

/**
 * Why a sample couldn't be taken.
 */
export type SampleProblem = { "type": "notAnalysed" } | { "type": "unreadable", problem: FileProblem, } | { "type": "emptyRegion" };

/**
 * Why a document couldn't be saved (FR-DATA-03), for the UI to word.
 */
export type SaveProblem = { "type": "file", problem: FileProblem, } | { "type": "newer", found: number, supported: number, } | { "type": "folderGone" };

export type Scan = { id: ScanId, 
/**
 * From the earliest capture time in the folder, editable (FR-LIB-05).
 */
scanDate: IsoDate | null, 
/**
 * The library's scan setup it was shot with (FR-IMP-06).
 */
scanSetupId: string | null, 
/**
 * A copy of that setup as it was when the scan was made or last given
 * a setup (FR-LENS-02): its flat-field, lens, k1 and mirror
 * are the ones the scan renders with. Editing the library's setup never changes
 * it, and the folder still describes itself in another library
 * (FR-LIB-12).
 */
setup: ScanSetup | null, 
/**
 * In file order.
 */
frames: Array<ScanFrame>, };

/**
 * A scan as "Locate…" tells it apart: its roll, its frames and when it
 * was scanned. A folder of RAW files without saved state has only its
 * files' count.
 */
export type ScanBrief = { roll: string | null, scan: ScanId | null, files: number, scanned: IsoDate | null, };

/**
 * A scan of a roll: where its folder was last seen, and what it held then.
 */
export type ScanEntry = { id: ScanId, path: string, 
/**
 * A cache of the scan folder's files, so the library opens without
 * reading every folder and offline scans still show their progress
 * (FR-LIB-11). The folder stays the source of truth: the summary is
 * rebuilt whenever its files are read.
 */
summary?: ScanSummary, };

/**
 * `<scan>/.halid/scan.json`: the scan, and a copy of its roll's
 * metadata, so the folder describes itself (FR-LIB-12).
 */
export type ScanFile = { schemaVersion: number, scan: Scan, roll: RollMeta, };

/**
 * A frame of a scan: one RAW file.
 */
export type ScanFrame = { id: FrameId, 
/**
 * The RAW file's name inside the scan folder.
 */
file: string, 
/**
 * Frame number in file order, from 1.
 */
index: number, 
/**
 * What the file was when it was last seen: how it is found again
 * after it's renamed (FR-DATA-07). Scans saved before M4 have none
 * until they are next read.
 */
identity?: RawIdentity, };

/**
 * A scan: `s-` and 12 hex digits.
 */
export type ScanId = string;

/**
 * What stage 3 needs from the scan rather than the frame: the lens's
 * distortion and the format's aspect.
 */
export type ScanOptics = { 
/**
 * The lens's radial distortion, from the scan's copy of its setup
 * (FR-LENS-05): a point at radius `r` from the capture's centre (as a
 * fraction of its half-diagonal) is captured at `r·(1 + k1·r²)`.
 * Positive is pincushion, negative barrel.
 */
k1: number, 
/**
 * The format's frame, width over height as it lies in the strip
 * (FR-LIB-04). `None` for other formats: the frame's own.
 */
aspect: number | null, 
/**
 * The captures are mirror images of the film, from the scan's copy of
 * its setup: every frame's output is flipped back (FR-GEO-03). Left out
 * when off, so the looks of scans that aren't keep their digests
 * (§9.4).
 */
mirrored?: boolean, };

/**
 * A reusable scanning setup, stored in the app config directory; scans
 * reference it by `id` (§9.6), which is random, as a scan's is: it travels
 * with their folders.
 */
export type ScanSetup = { id: string, name: string, 
/**
 * Path to the flat-field RAW.
 */
flatField: string | null, lens: string | null, magnification: number | null, 
/**
 * The lens's radial distortion (FR-LENS-05). 0 is none.
 */
k1: number, 
/**
 * Its captures are mirror images of the film: film loaded emulsion side
 * to the camera. Every frame is flipped back (FR-GEO-03).
 */
mirrored: boolean, 
/**
 * How many times its flat-field, k1 or mirror was corrected (FR-LENS-02):
 * the film side an import picks counts, the new flat-field it brings
 * doesn't. A scan's copy has the count of the setup it took, or last
 * chose to keep its own over.
 */
edits: number, };

/**
 * The open scan, whole.
 */
export type ScanSnapshot = { roll: RollId, scan: Scan, variant: VariantView, 
/**
 * In frame order.
 */
frames: Array<FrameView>, 
/**
 * Frames per strip, from the roll's format (§5.1).
 */
framesPerStrip: number, offline: boolean, 
/**
 * Where its state is kept when its folder can't take it (FR-DATA-02).
 */
keptAt: string | null, };

export type ScanSummary = { scanDate: IsoDate | null, scanSetupId: string | null, 
/**
 * The scan's own copy of its setup (FR-LENS-02): what the roll page
 * shows, offline too.
 */
setup?: ScanSetup, 
/**
 * The scan's frames, in order.
 */
frames: Array<FrameId>, variants: Array<VariantSummary>, };

export type ScanToLoad = { scan: ScanId, folder: string, };

/**
 * Whose setting a control changes.
 */
export type Scope = "variant" | "frame" | "preferences";

/**
 * An answer to what an import does with the settings a folder has
 * (FR-IMP-09).
 */
export type SettingsAnswer = "keep" | "startOver" | "openRoll" | "newVariant";

/**
 * What an import does with the settings a folder already has (FR-IMP-09):
 * the person's answer when it asked.
 */
export type SettingsChoice = "keep" | "startOver";

/**
 * How a setup renders differently from a scan's copy of it.
 */
export type SetupChange = { "type": "mirrored", now: boolean, } | { "type": "flatField", now: string | null, } | { "type": "distortion" };

/**
 * The scan setup an import asks for (FR-IMP-06, FR-LENS-02): the core
 * reuses the setup with this name and flat-field, or saves a new one.
 */
export type SetupDraft = { name: string, flat: string | null, 
/**
 * Whether the film faced the camera emulsion side, so its captures are
 * mirrored (FR-GEO-03). `None` keeps the setup's: a new one isn't.
 */
mirrored: boolean | null, };

/**
 * A scan setup's fields to change; those left out stay. An empty lens, or
 * a magnification of 0, is none.
 */
export type SetupPatch = { name?: string, lens?: string, magnification?: number, k1?: number, mirrored?: boolean, };

/**
 * A setup in the library, with how it has been used.
 */
export type SetupView = { 
/**
 * The library's scans made with it.
 */
scans: number, 
/**
 * The newest of their scan dates.
 */
lastUsed: IsoDate | null, 
/**
 * The newest scan's folder: what a new flat-field is checked against.
 */
folder: string | null, id: string, name: string, 
/**
 * Path to the flat-field RAW.
 */
flatField: string | null, lens: string | null, magnification: number | null, 
/**
 * The lens's radial distortion (FR-LENS-05). 0 is none.
 */
k1: number, 
/**
 * Its captures are mirror images of the film: film loaded emulsion side
 * to the camera. Every frame is flipped back (FR-GEO-03).
 */
mirrored: boolean, 
/**
 * How many times its flat-field, k1 or mirror was corrected (FR-LENS-02):
 * the film side an import picks counts, the new flat-field it brings
 * doesn't. A scan's copy has the count of the setup it took, or last
 * chose to keep its own over.
 */
edits: number, };

/**
 * `setups.json` in the app config directory (FR-LENS-02).
 */
export type SetupsFile = { schemaVersion: number, setups: Array<ScanSetup>, };

/**
 * When the roll was shot (FR-LIB-05): a single day (`start` only) or a
 * range. Both are optional.
 */
export type ShotDates = { start?: IsoDate, end?: IsoDate, };

/**
 * Who decided whether a frame is skipped (FR-LAB-19).
 */
export type SkipBy = "nobody" | { "app": Blank } | "operator";

/**
 * Every sort breaks ties by shot date, newest first, then by the order
 * within the day, latest first.
 */
export type Sort = "shot" | "scan" | "stock" | "name";

/**
 * What a scan's frames are rendered from: its files, and its lens and
 * format.
 */
export type Source = { folder: string, 
/**
 * The scan setup's flat-field frame, if it has one.
 */
flat: string | null, 
/**
 * The scan setup's k1 and mirror, and the roll's format, for stage 3.
 */
optics: ScanOptics, };

/**
 * The least and the most of a value.
 */
export type Span = { least: number, most: number, };

/**
 * Why a folder's saved state can't be read (NFR-REL-02).
 */
export type StateProblem = { "type": "newer", file: string, found: number, supported: number, } | { "type": "damaged", file: string, } | { "type": "unreadable", file: string, problem: FileProblem, };

/**
 * Status is one switch in the filter bar, but three separate questions: an
 * offline roll is also in progress or done.
 */
export type Status = "inProgress" | "done" | "offline";

/**
 * How keys and readouts express steps (FR-LAB-04, -05). Steps are stored
 * in the print-density convention (`+D` darker, `+C` more cyan); the
 * convention only changes what a key does and how a step reads, never a
 * render, so a scan looks the same to everyone who opens it.
 */
export type StepConvention = { 
/**
 * Steps per keypress with Shift (default ×4).
 */
coarseMultiplier: number, 
/**
 * FR-LAB-05: `+D` lightens.
 */
invertDensity: boolean, 
/**
 * FR-LAB-05: `+C`, `+M` and `+Y` remove their colour.
 */
invertColor: boolean, };

/**
 * A roll's stock: a copy of a catalog entry or a custom stock, so a scan
 * folder still describes itself in another library (§9.6).
 */
export type Stock = { 
/**
 * A catalog ID (`kodak-portra-400`), or `custom-` and a slug of the name.
 */
id: string, name: string, process: Process, iso?: number, };

export type StockValue = { id: string, name: string, };

/**
 * `stocks.json` in the app config directory: custom stocks, saved for
 * reuse (FR-LIB-03).
 */
export type StocksFile = { schemaVersion: number, stocks: Array<Stock>, };

/**
 * Where the operator was, restored on reopen (FR-DATA-04).
 */
export type StripState = { 
/**
 * The active frame's number (file order, from 1).
 */
activeFrame: number, };

/**
 * The flat-field an import suggests, and where it comes from.
 */
export type SuggestedFlat = { path: string, from: FlatFrom, };

/**
 * What the core offers the user ([`Event::Suggested`]).
 */
export type Suggestion = { "type": "flipScan", scan: ScanId, };

/**
 * What a region of a capture lies on (FR-GEO-05; the base eyedropper,
 * FR-CONV-03).
 */
export type Surface = "rebate" | "image" | "hole" | "holder";

/**
 * What's wrong with a template, and where: characters `start..end`.
 */
export type TemplateError = { problem: TemplateProblem, start: number, end: number, };

export type TemplateProblem = { "type": "unknownToken", name: string, suggestion: Token | null, } | { "type": "unclosed" } | { "type": "strayClose" } | { "type": "widthOnText", token: Token, } | { "type": "badWidth", token: Token, } | { "type": "empty" };

/**
 * The UI's colours (NFR-ACC-01). High contrast is a brighter variant of
 * the same dark palette (§10).
 */
export type Theme = "auto" | "standard" | "highContrast";

export type Thing = "roll" | "scan" | "variant" | "frame" | "setup" | "recipe" | "exportPreset" | "job" | "earlierSettings";

/**
 * A TIFF's compression (FR-EXP-01).
 */
export type TiffCompression = "deflate" | "none";

/**
 * A token of the template (FR-EXP-04), named as the template writes it.
 */
export type Token = "original" | "roll" | "stock" | "scan" | "variant" | "frame" | "n" | "shotDate" | "scanDate";

/**
 * What a token's value is: text, or a number, which takes a width.
 */
export type TokenKind = "text" | "number";

/**
 * A token as the catalog carries it.
 */
export type TokenSpec = { token: Token, 
/**
 * As the template writes it, without braces: `shotDate`.
 */
name: string, kind: TokenKind, };

export type TokenValue = { token: Token, value: string, };

/**
 * The UI's scale, in percent: 100 to 200 (NFR-ACC-01).
 */
export type UiScale = number;

/**
 * How a range's numbers read.
 */
export type Unit = "density" | "percent" | "degrees" | "times" | "pixels" | "number";

/**
 * A library scan whose saved state can't be read, and why (NFR-REL-02).
 */
export type UnreadableScan = { scan: ScanId, problem: StateProblem, };

export type Variant = { variant: VariantMeta, base: BaseSettings, levels: LevelsSettings, strip: StripState, 
/**
 * Every frame of the scan, by ID.
 */
frames: { [key in FrameId]: FrameEdit }, 
/**
 * The variant's copy of the recipe it uses (FR-ADJ-06).
 */
recipe?: Recipe, };

/**
 * A variant, unique within its scan: `default` for a scan's first
 * variant, `v-` and 8 hex digits for the others.
 */
export type VariantId = string;

/**
 * A variant's settings that apply to every frame: its film type, B&W
 * source, base and levels. With a frame's own settings, they are
 * everything its render depends on (besides the source files and the
 * preferences).
 */
export type VariantLook = { filmType: FilmType, bwSource: BwSource, base: BaseSettings, levels: LevelsSettings, 
/**
 * Under every frame's own steps (FR-ADJ-06).
 */
recipe?: Recipe, };

export type VariantMeta = { id: VariantId, name: string, 
/**
 * Set from the stock's process at import, changeable per variant
 * (FR-IMP-05).
 */
filmType: FilmType, 
/**
 * The channel a B&W frame is made from (FR-CONV-05).
 */
bwSource: BwSource, };

export type VariantSource = { "type": "duplicate", variant: VariantId, } | { "type": "auto" };

export type VariantSummary = { id: VariantId, name: string, filmType: FilmType, 
/**
 * Each frame's state, in frame order: the library and roll page show
 * them on strips of rolls that aren't open.
 */
states: Array<FrameState>, 
/**
 * Each frame's rendered look ([`VariantLook::digest`]), in frame
 * order: what names its cached thumbnail, offline too (FR-LIB-11).
 */
looks: Array<string>, };

/**
 * A variant's own settings, without its frames.
 */
export type VariantView = { scan: ScanId, meta: VariantMeta, base: BaseSettings, levels: LevelsSettings, strip: StripState, 
/**
 * Its own settings as the registry reads them, by control.
 */
controls: { [key in Control]?: ControlValue }, 
/**
 * Why its last analysis found no base and levels, if it didn't.
 */
problem: AnalysisProblem | null, 
/**
 * Its copy of the recipe it uses (FR-ADJ-06), which the header names.
 */
recipe: Recipe | null, };

/**
 * How the frame view is turned and flipped: a box drawn in it is in its
 * coordinates (FR-GEO-03, -04).
 */
export type ViewTurn = { rotate90: number, flip: boolean, };

/**
 * The frame a job is writing.
 */
export type Writing = { number: number, name: string, };

export type YearMonth = { year: number, 
/**
 * 1 to 12.
 */
month: number, };

/** The schema version of a scan's `scan.json` and variant files (§9.6). */
export const SCHEMA_VERSION = 4;

/** `library.json`'s schema version. */
export const LIBRARY_SCHEMA_VERSION = 1;

/** What start over sets damaged settings aside as, `<.halid>.damaged`. */
export const ASIDE_DAMAGED = "damaged";
