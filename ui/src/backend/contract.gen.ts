// The contract between the UI and the backend (SPEC §9.3), generated from the
// Rust types in crates/halid-state and crates/halid-core. Do not edit: run
//   FC_UPDATE_CONTRACT=1 cargo test -p halid-state --features ts --test contract

/**
 * The step sizes and the ×4 come from the preferences; the UI never computes a correction.
 */
export type Action = { "type": "step", control: LabControl, direction: Direction, coarse: boolean, 
/**
 * The key held, or pressed again quickly, on the same frame.
 */
run?: RunId, } | { "type": "accept" } | { "type": "toggleAccept" } | { "type": "toggleSkip" } | { "type": "copyPrevious" } | { "type": "reset" } | { "type": "applyToRemaining" } | { "type": "control", control: Control, op: Op, 
/**
 * The run it is a step of: a drag, or a key's, as `Step`'s.
 */
run?: RunId, } | { "type": "resetCorrections" } | { "type": "resetColour" } | { "type": "resetFineTune" } | { "type": "setCrop", crop: Crop, } | { "type": "resetCrop" } | { "type": "placeCorners", corners: [[number, number], [number, number], [number, number], [number, number]], } | { "type": "teachRoll" };

export type AnalyseFrame = { frame: FrameId, file: string, 
/**
 * Where it lies on its capture: the roll's statistics don't follow framing (FR-LVL-05).
 */
geometry: Geometry, 
/**
 * Skipped frames are left out of the base and the roll levels (FR-LAB-08).
 */
skipped: boolean, 
/**
 * A frame nobody else has decided the skip of, with the preference on (FR-LAB-19).
 */
findBlank: boolean, };

export type AnalysisProblem = "noBase";

/**
 * While another of its scope has one of these values; its value is kept meanwhile.
 */
export type Applies = { control: Control, is: Array<string>, };

export type BaseMode = "auto" | "manual";

export type BaseSettings = { mode: BaseMode, 
/**
 * Linear camera RGB after the flat-field, at the roll's scan exposure.
 */
rgb: [number, number, number] | null, 
/**
 * The frame a manual base was sampled from, by number (FR-CONV-03).
 */
frame?: number | null, 
/**
 * Stops from the roll's, from EXIF (FR-CONV-02); a frame not in it was scanned at the roll's.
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

export type Blank = "unexposed" | "leader";

export type BwSource = "luminance" | "r" | "g" | "b";

export type CaptureWindow = { first: IsoDateTime, last: IsoDateTime, };

export type CatalogStock = { id: string, manufacturer: string, 
/**
 * The full name, manufacturer included: "Kodak Portra 400".
 */
name: string, process: Process, iso: number, formats: Array<FilmSize>, };

/**
 * The change an undo or redo took back or brought back, for its message.
 */
export type Change = { "type": "accept" } | { "type": "skip" } | { "type": "unaccept" } | { "type": "unskip" } | { "type": "steps", by: LabCorrection, } | { "type": "frames" } | { "type": "variant" };

/**
 * The core's commands (§9.3); one needing I/O first is held until the shell has answered.
 */
export type Command = { "type": "snapshot" } | { "type": "getCatalog" } | { "type": "checkFlat", flat: string, folder: string | null, } | { "type": "exportKeyMap", path: string, } | { "type": "readKeyMap", path: string, } | { "type": "scanCamera" } | { "type": "importScan", path: string, target: ImportTarget, setup: SetupDraft | null, recipe: string | null, scanDate: IsoDate | null, settings: SettingsChoice | null, 
/**
 * The roll went in upside down: the new scan starts turned 180° (FR-GEO-12).
 */
upsideDown?: boolean, } | { "type": "bringBack", scan: ScanId, name: string, } | { "type": "relinkScan", scan: ScanId, path: string, } | { "type": "checkScans" } | { "type": "keepMine", scan: ScanId, } | { "type": "takeTheirs", scan: ScanId, } | { "type": "scanFolder", path: string, } | { "type": "findScans", path: string, } | { "type": "closeFindScans" } | { "type": "addFoundScans" } | { "type": "startOver", scan: ScanId, } | { "type": "earlierSettings", scan: ScanId, } | { "type": "pickNeutral", frame: FrameId, region: Crop, apply: boolean, } | { "type": "sampleBase", frame: FrameId, region: Crop, apply: boolean, } | { "type": "setLibraryQuery", query: LibraryQuery, } | { "type": "suggestRollName", stock: Stock | null, shot: ShotDates, } | { "type": "suggestNames", field: NameField, typed: string, roll: RollId | null, } | { "type": "updateRollMeta", roll: RollId, patch: RollPatch, } | { "type": "addCustomStock", name: string, process: Process, iso?: number, } | { "type": "setPreferences", preferences: Preferences, } | { "type": "setPreference", control: Control, op: Op, } | { "type": "setKeyMap", overrides: Array<KeyOverride>, } | { "type": "createSetup", name: string, } | { "type": "updateSetup", setup: string, patch: SetupPatch, } | { "type": "setSetupFlat", setup: string, flat: string | null, } | { "type": "deleteSetup", setup: string, } | { "type": "setScanSetup", scan: ScanId, setup: string, apply: boolean, } | { "type": "keepScanSetup", scan: ScanId, } | { "type": "createRecipe", name: string, from: FrameId, } | { "type": "updateRecipe", recipe: string, patch: RecipePatch, } | { "type": "deleteRecipe", recipe: string, } | { "type": "setVariantRecipe", scan: ScanId, variant: VariantId, recipe: string | null, } | { "type": "createExportPreset", name: string, } | { "type": "renameExportPreset", preset: string, name: string, } | { "type": "saveExportPreset", preset: string, } | { "type": "deleteExportPreset", preset: string, } | { "type": "chooseExportPreset", preset: string | null, } | { "type": "relinkFlat", scan: ScanId, flat: string, } | { "type": "createVariant", scan: ScanId, from: VariantSource, name: string | null, } | { "type": "getVariant", scan: ScanId, variant: VariantId, } | { "type": "setRollVariant", variant: Pick | null, } | { "type": "variantControl", scan: ScanId, variant: VariantId, control: Control, op: Op, } | { "type": "renameVariant", scan: ScanId, variant: VariantId, name: string, } | { "type": "deleteVariant", scan: ScanId, variant: VariantId, apply: boolean, } | { "type": "setPick", roll: RollId, pick: Pick, } | { "type": "removeFromLibrary", target: RemoveTarget, apply: boolean, } | { "type": "libraryUndo" } | { "type": "libraryRedo" } | { "type": "closeFolder" } | { "type": "changeImport", patch: ImportPatch, } | { "type": "checkImportFlat" } | { "type": "openScan", scan: ScanId, variant: VariantId, } | { "type": "closeScan" } | { "type": "applyAction", frame: FrameId, action: Action, 
/**
 * The frame the cursor moves on to with it, as Edit's accept and skip do: an undo there
 * takes it back, while nothing has changed since (FR-LAB-11).
 */
movesTo?: FrameId, } | { "type": "copySettings", frame: FrameId, } | { "type": "paste", frames: Array<FrameId>, groups?: Array<PasteGroup>, } | { "type": "decide", frames: Array<FrameId>, decision: Decision, 
/**
 * The frame the cursor moves on to with it, as accept strip does: an undo there takes it
 * back, while nothing has changed since (FR-LAB-11).
 */
movesTo?: FrameId, } | { "type": "sync", from: FrameId, frames: Array<FrameId>, groups?: Array<PasteGroup>, } | { "type": "applyGeometry", from: FrameId, frames: Array<FrameId>, } | { "type": "fitCrop", frame: FrameId, crop?: Crop, hold: CropHold, drawnIn?: ViewTurn, } | { "type": "fitCorners", frame: FrameId, corners: [[number, number], [number, number], [number, number], [number, number]], hold: CornersHold, how: CornersFit, } | { "type": "detectAgain", frames: Array<FrameId>, } | { "type": "flipScan", frame: FrameId, } | { "type": "turnScan", frame: FrameId, } | { "type": "undo", frame: FrameId, only?: Only, } | { "type": "redo", frame: FrameId, only?: Only, } | { "type": "setActiveFrame", frame: FrameId, } | { "type": "namePreview", frame: FrameId, } | { "type": "planExport", scan: ScanId, variant: VariantId, scope: ExportScope, } | { "type": "export", scan: ScanId, variant: VariantId, offer: ExportOffer, } | { "type": "cancelJob", job: number, } | { "type": "cancelAll" } | { "type": "retryJob", job: number, } | { "type": "clearJobs" } | { "type": "gpuFixtures" } | { "type": "reportGpu", report: GpuReport, };

/**
 * Why a command was refused; the UI words the message.
 */
export type CommandError = { "type": "notFound", what: Thing, id: string, } | { "type": "offline", scan: ScanId, } | { "type": "noOpenScan" } | { "type": "inactive", control: LabControl, } | { "type": "lastVariant" } | { "type": "emptyName" } | { "type": "nameTaken", name: string, } | { "type": "emptyFolder" } | { "type": "unreadable", file: string, problem: FileProblem, } | { "type": "notWritten", file: string, problem: FileProblem, } | { "type": "emptyRegion" } | { "type": "alreadyInLibrary", scan: ScanId, } | { "type": "settingsFound" } | { "type": "notLoaded", scan: ScanId, } | { "type": "badValue", control: Control, } | { "type": "wrongScope", control: Control, scope: Scope, } | { "type": "inactiveControl", control: Control, } | { "type": "notRendered" } | { "type": "converting", frames: Array<number>, } | { "type": "notOnRebate", on: Surface, } | { "type": "nothingCopied" } | { "type": "notAnalysed", scan: ScanId, } | { "type": "noCapture" } | { "type": "notThisScan", expected: ScanBrief, found: ScanBrief, } | { "type": "unreadableState", problem: StateProblem, } | { "type": "noSavedState", scan: ScanId, } | { "type": "notDamaged", scan: ScanId, } | { "type": "exportBlocked", block: ExportBlock, } | { "type": "nothingToExport" } | { "type": "nothingFound" };

export type Control = "process" | "bwSource" | "baseMode" | "levelsFrom" | "clipLow" | "clipHigh" | "levels" | "blackR" | "blackG" | "blackB" | "whiteR" | "whiteG" | "whiteB" | "fineTuneLinked" | "perspective" | "straighten" | "rotate" | "flip" | "stepDensity" | "stepColor" | "stepContrast" | "stepSaturation" | "coarseMultiplier" | "invertDensity" | "invertColor" | "keyPreset" | "previewRendering" | "beforeShows" | "theme" | "uiScale" | "editFilmstrip" | "skipBlanks" | "teachFromPlaced" | "checkUpdates" | "exportFormat" | "exportCompression" | "exportQuality" | "exportSpace" | "exportSize" | "exportLongEdge" | "exportMetadata" | "exportDestination" | "exportFolder" | "exportTemplate" | "exportIfExists";

export type ControlKind = { "type": "range", min: number, max: number, step: number, coarse: number, default: number, unit: Unit, } | { "type": "choice", choices: Array<string>, default: string, } | { "type": "toggle", default: boolean, } | { "type": "text", default: string, maxLength: number, };

export type ControlSpec = { control: Control, scope: Scope, group: PasteGroup | null, kind: ControlKind, 
/**
 * None: it always applies.
 */
applies: Applies | null, };

/**
 * Its control's kind says which; a choice is named as in the contract.
 */
export type ControlValue = boolean | number | string;

export type Copied = { frame: FrameId, 
/**
 * Its frame number, from 1.
 */
index: number, edit: FrameEdit, 
/**
 * Straighten and rotate as its scan showed them (FR-GEO-03, -04).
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

export type CornerOrigin = "detected" | "unsure" | "placed";

export type Corners = { 
/**
 * TL, TR, BR, BL as captured, in full-resolution source pixels.
 */
points: [[number, number], [number, number], [number, number], [number, number]], origin: CornerOrigin, };

export type CornersFit = { "type": "free" } | { "type": "snap", tolerance: number, } | { "type": "next", outward: boolean, };

export type CornersHold = { "type": "corner", corner: number, } | { "type": "side", side: number, };

/**
 * Normalised to the straightened frame: top-left corner and size, 0–1.
 */
export type Crop = { x: number, y: number, w: number, h: number, };

/**
 * What a crop drawn by hand holds on to as it is fitted inside the picture.
 */
export type CropHold = { "type": "centre" } | { "type": "size" } | { "type": "side", side: CropSide, at: number, } | { "type": "point", at: [number, number], };

/**
 * A side of a crop box, as the frame view shows it.
 */
export type CropSide = "left" | "right" | "top" | "bottom";

/**
 * "2 of 2" (FR-LIB-08).
 */
export type DayPlace = { place: number, of: number, };

/**
 * What several frames take at once: a skipped one is accepted only once it's unskipped (§5.3).
 */
export type Decision = "accept" | "toggleAccept" | "toggleSkip";

export type Destination = "beside" | "folder";

export type Direction = "increase" | "decrease";

export type Doc = { "type": "library", file: LibraryFile, } | { "type": "customStocks", file: StocksFile, } | { "type": "setups", file: SetupsFile, } | { "type": "recipes", file: RecipesFile, } | { "type": "exportPresets", file: ExportPresetsFile, } | { "type": "preferences", file: PreferencesFile, } | { "type": "keyMap", file: KeyMapFile, } | { "type": "scan", folder: string, file: ScanFile, 
/**
 * The file as last read or written here: one changed since isn't written over (FR-DATA-09).
 */
base: Stamp | null, } | { "type": "variant", folder: string, scan: ScanId, 
/**
 * The scan's, which a folder with no saved state must hold the RAW files of (FR-LIB-11).
 */
frames: Array<ScanFrame>, variant: Variant, base: Stamp | null, };

export type DocRef = { "type": "library" } | { "type": "customStocks" } | { "type": "setups" } | { "type": "recipes" } | { "type": "exportPresets" } | { "type": "preferences" } | { "type": "keyMap" } | { "type": "scan", scan: ScanId, } | { "type": "variant", scan: ScanId, variant: VariantId, };

/**
 * Set aside in a scan's folder by start over (FR-DATA-08), as `<.halid>.<name>`.
 */
export type EarlierSettings = { 
/**
 * "previous", "previous-2", "damaged"…
 */
name: string, 
/**
 * Every file of them, read without changing anything.
 */
settings: FolderSettings, };

export type Effect = { "type": "write", doc: DocRef, } | { "type": "dropPreviews", scan: ScanId, folder: string, files: Array<string>, } | { "type": "deleteVariant", folder: string, scan: ScanId, variant: VariantId, } | { "type": "readScan", scan: ScanId, folder: string, unreadable: StateProblem | null, } | { "type": "lookFor", folders: Array<ScanToLoad>, } | { "type": "lookAfter", scan: ScanId, folder: string, } | { "type": "checkDestination", folder: string, names: Array<string>, } | { "type": "checkWritable", folder: string, } | { "type": "saveAll" } | { "type": "keepThumbs", scans: Array<ScanId>, } | { "type": "analyse", scan: ScanId, variant: VariantId, rev: number, source: Source, look: VariantLook, frames: Array<AnalyseFrame>, 
/**
 * For the roll levels when the roll's own axis is unclear (FR-LVL-07).
 */
stockAxis: StockAxis | null, } | { "type": "render", scan: ScanId, variant: VariantId, source: Source, look: VariantLook, lab: LabConfig, frames: Array<RenderFrame>, } | { "type": "frameFiles", scan: ScanId, folder: string, frames: Array<ScanFrame>, } | { "type": "checkFlats", flats: Array<string>, } | { "type": "findFlats", flats: Array<FlatGuess>, } | { "type": "checkImportFlat", flat: string, folder: string, rev: number, } | { "type": "readFolder", path: string, rev: number, files: Array<string>, } | { "type": "stopReadingFolder" } | { "type": "checkFlat", flat: string, folder: string | null, } | { "type": "writeKeyMap", path: string, overrides: Array<KeyOverride>, } | { "type": "readKeyMap", path: string, } | { "type": "sampleNeutral", job: SampleJob, region: Crop, apply: boolean, } | { "type": "sampleBase", job: SampleJob, region: Crop, apply: boolean, } | { "type": "readRelink", scan: ScanId, chosen: string, others: Array<ScanToLoad>, } | { "type": "findScans", root: string, rev: number, } | { "type": "stopFindingScans" } | { "type": "readFound", rev: number, folders: Array<string>, } | { "type": "checkFolders", folders: Array<FolderToCheck>, } | { "type": "checkSaved", scan: ScanId, folder: string, rev: number, } | { "type": "saveAgain", scans: Array<ScanId>, } | { "type": "listFolder", path: string, } | { "type": "peekEarlier", scan: ScanId, folder: string, name: string, } | { "type": "bringBack", scan: ScanId, folder: string, name: string, } | { "type": "swapBack", folder: string, own: string | null, name: string, } | { "type": "readImport", path: string, target: ImportTarget, setup: SetupDraft | null, recipe: string | null, scanDate: IsoDate | null, settings: SettingsChoice | null, upsideDown: boolean, } | { "type": "startOver", scan: ScanId, folder: string, } | { "type": "readCamera", raw: string, } | { "type": "readEarlier", folder: string, } | { "type": "setAside", folder: string, name: string, } | { "type": "showFolder", rev: number, } | { "type": "export", job: ExportJob, } | { "type": "cancelExport", job: number, };

export type Event = { "type": "library", rolls: Array<RollEntry>, offline: Array<ScanId>, unreadable: Array<UnreadableScan>, customStocks: Array<Stock>, setups: Array<SetupView>, flats: Array<FlatCheck>, } | { "type": "rollsChanged", rolls: Array<RollEntry>, } | { "type": "rollsRemoved", rolls: Array<RollId>, } | { "type": "scanStatus", scan: ScanId, offline: boolean, } | { "type": "scanUnreadable", scan: ScanId, problem: StateProblem | null, } | { "type": "customStocks", stocks: Array<Stock>, } | { "type": "setups", setups: Array<SetupView>, } | { "type": "recipes", recipes: Array<Recipe>, byStock: { [key in string]: string }, } | { "type": "exportPresets", presets: Array<ExportPreset>, changed: boolean, } | { "type": "flats", flats: Array<FlatCheck>, } | { "type": "preferences", preferences: Preferences, controls: { [key in Control]?: ControlValue }, } | { "type": "importProgress", scan: ScanId, total: number, read: number, detected: number, rendered: number, failed: Array<string>, check: Array<FrameId>, done: boolean, } | { "type": "folderReading", reading: FolderReading | null, } | { "type": "folderListed", listing: FolderListing | null, } | { "type": "findScans", find: FindView | null, } | { "type": "import", import: ImportView, } | { "type": "libraryView", view: LibraryView, } | { "type": "scanOpened", snapshot: ScanSnapshot, } | { "type": "scanClosed" } | { "type": "framesChanged", frames: Array<FrameView>, } | { "type": "variantChanged", variant: VariantView, } | { "type": "rollVariant", variant: VariantView | null, } | { "type": "frameRendered", frame: FrameId, rev: number, stats: RenderStats, verdict: Verdict, } | { "type": "saveFailed", doc: DocRef, problem: SaveProblem, } | { "type": "variantNotDeleted", scan: ScanId, variant: VariantId, problem: SaveProblem, } | { "type": "scanKeptAt", scan: ScanId, at: string | null, } | { "type": "restored", files: Array<string>, } | { "type": "changedElsewhere", scans: Array<ScanId>, } | { "type": "scanReloaded", scan: ScanId, } | { "type": "suggested", suggestion: Suggestion, } | { "type": "taught", frame: number, frames: number, } | { "type": "previewMode", mode: PreviewMode, } | { "type": "clipboard", copied: Copied, } | { "type": "keyMap", overrides: Array<KeyOverride>, } | { "type": "destination", folder: string, writable: boolean, } | { "type": "exports", jobs: Array<JobView>, };

export type ExistingScan = { file: ScanFile, variants: Array<Variant>, stamps: Stamps, };

export type ExportBlock = { "type": "offline" } | { "type": "notAnalysed" } | { "type": "template", error: TemplateError, } | { "type": "noFolder" } | { "type": "notWritable", folder: string, };

/**
 * For the UI to word (NFR-REL-03); what the system said is in the log (FR-HELP-04).
 */
export type ExportFailure = { "type": "rawGone", file: string, } | { "type": "unreadable", file: string, problem: FileProblem, } | { "type": "notWritten", problem: FileProblem, } | { "type": "internal" };

export type ExportFormat = "tiff16" | "jpeg";

export type ExportFrame = { render: RenderFrame, name: string, };

export type ExportJob = { job: number, source: Source, look: VariantLook, lab: LabConfig, 
/**
 * Made when it isn't there.
 */
destination: string, output: OutputSpec, ifExists: IfExists, 
/**
 * The roll's details for the files (FR-EXP-07); none when the settings leave them out.
 */
roll: RollMeta | null, frames: Array<ExportFrame>, };

export type ExportNote = "noneAccepted";

export type ExportOffer = { "type": "accepted" } | { "type": "notSkipped" } | { "type": "all" } | { "type": "frame", frame: FrameId, } | { "type": "frames", frames: Array<FrameId>, };

export type ExportPlan = { roll: RollId, scan: ScanId, scanNumber: number, variant: VariantId, variantName: string, pick: boolean, scope: ExportScope, 
/**
 * The frames by state, as frame numbers.
 */
accepted: Array<number>, corrected: Array<number>, auto: Array<number>, skipped: Array<number>, 
/**
 * The main one first; empty when there's nothing to export.
 */
offers: Array<Offer>, note: ExportNote | null, settings: ExportSettings, greyscale: boolean, 
/**
 * None while no folder is chosen.
 */
destination: string | null, 
/**
 * The main offer's file names, folders and extension included; empty when the template fails.
 */
names: Array<string>, 
/**
 * The first name, as the file name field shows it; none for a scan without frames.
 */
preview: NamePreview | null, blocked: ExportBlock | null, };

/**
 * Choosing one sets every setting; changing one afterwards leaves the preset as it was.
 */
export type ExportPreset = { 
/**
 * Unique among the presets.
 */
name: string, settings: ExportSettings, };

/**
 * `export-presets.json` (FR-EXP-08).
 */
export type ExportPresetsFile = { schemaVersion: number, presets: Array<ExportPreset>, };

export type ExportScope = { "type": "roll" } | { "type": "frame", frame: FrameId, } | { "type": "frames", frames: Array<FrameId>, };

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
 * The roll's details and the scanning camera's (FR-EXP-07).
 */
metadata: boolean, destination: Destination, 
/**
 * With [`Destination::Folder`]; none until one is chosen.
 */
folder: string | null, 
/**
 * Kept as typed; its errors are reported where it's used.
 */
template: string, ifExists: IfExists, };

export type ExportSize = "full" | "longEdge";

/**
 * A capture's exposure, as an import compares it across a roll (FR-IMP-10).
 */
export type Exposure = { 
/**
 * Seconds.
 */
time: number, 
/**
 * None when the lens doesn't tell the camera, as a manual or adapted one doesn't.
 */
aperture: number | null, iso: number | null, };

/**
 * Each setting's span across a folder's frames, the flat left out (FR-IMP-10).
 */
export type ExposureRange = { 
/**
 * Seconds.
 */
time: Span, aperture: Span | null, iso: Span | null, };

/**
 * The facts the shell reports: results of file I/O and background work.
 */
export type Fact = { "type": "started" } | { "type": "scanLoaded", scan: ScanId, file: ScanFile, variants: Array<Variant>, files: Array<RawFile>, keptAt: string | null, stamps: Stamps, } | { "type": "scanUnavailable", scan: ScanId, 
/**
 * The topmost folder of its path that's gone; none when its folder is there.
 */
gone: string | null, } | { "type": "lookedFor", gone: Array<GoneScan>, } | { "type": "lookedAfter", scan: ScanId, folder: string, gone: string | null, } | { "type": "foldersChecked", folders: Array<FolderCheck>, } | { "type": "scanUnreadable", scan: ScanId, problem: StateProblem, } | { "type": "relink", scan: ScanId, chosen: FoundFolder, others: Array<FoundScan>, } | { "type": "folderFound", path: string, files: Array<string>, settings: FolderSettings | null, beside: Array<Neighbour>, } | { "type": "folderProgress", rev: number, read: number, } | { "type": "folderRead", rev: number, files: Array<RawGlance>, } | { "type": "findProgress", rev: number, looked: number, found: number, } | { "type": "scansFound", rev: number, looked: number, found: Array<SettingsFound>, } | { "type": "foundRead", rev: number, folders: Array<FoundFolder>, restored: Array<string>, } | { "type": "import" } & FolderImport | { "type": "rendered", scan: ScanId, variant: VariantId, frame: FrameId, rev: number, stats: RenderStats, capture: [number, number], } | { "type": "saveFailed", doc: DocRef, problem: SaveProblem, } | { "type": "variantNotDeleted", scan: ScanId, variant: VariantId, problem: SaveProblem, } | { "type": "keptAt", scan: ScanId, at: string | null, } | { "type": "saved", doc: DocRef, stamp: Stamp, keptAt: string | null, } | { "type": "changedElsewhere", doc: DocRef, stamp: Stamp, } | { "type": "savedChecked", scan: ScanId, rev: number, stamps: Stamps | null, } | { "type": "savedAll" } | { "type": "restored", files: Array<string>, } | { "type": "startingOver", scan: ScanId, files: Array<RawFile>, } | { "type": "flatChecked", check: FlatReport, } | { "type": "keyMapWritten", path: string, problem: FileProblem | null, } | { "type": "keyMapRead", overrides: Array<KeyOverride>, problem: StateProblem | null, } | { "type": "sampleFailed", scan: ScanId, file: string, problem: SampleProblem, } | { "type": "cameraRead", camera: string | null, } | { "type": "earlierRead", earlier: Array<EarlierSettings>, } | { "type": "setAside", folder: string, problem: FileProblem | null, } | { "type": "earlierPeeked", scan: ScanId, name: string, settings: FolderSettings | null, files: Array<string>, } | { "type": "broughtBack", scan: ScanId, name: string, path: string, files: Array<RawFile>, state: FolderState, setAside: string | null, keptAt: string | null, restored: Array<string>, } | { "type": "notBroughtBack", folder: string, problem: FileProblem, } | { "type": "analysed", scan: ScanId, variant: VariantId, rev: number, base: [number, number, number] | null, 
/**
 * In stops from the roll's, where it differs: what each frame's base follows (FR-CONV-02).
 */
exposure: { [key in FrameId]: number }, roll: Levels | null, 
/**
 * The roll's own, when clear (FR-LVL-07).
 */
neutralAxis: NeutralAxis | null, 
/**
 * The analysis's, when `roll` took it for want of its own.
 */
stockAxis: StockAxis | null, blanks: Array<FoundBlank>, } | { "type": "frameRead", scan: ScanId, frame: FrameId, problem: FileProblem | null, } | { "type": "renderFailed", scan: ScanId, variant: VariantId, frame: FrameId, rev: number, problem: FileProblem, } | { "type": "analysisFailed", scan: ScanId, variant: VariantId, rev: number, problem: AnalysisProblem, } | { "type": "frameDetected", scan: ScanId, variant: VariantId, rev: number, frame: FrameId, corners: Corners | null, edges: [Array<[[number, number], [number, number]]>, Array<[[number, number], [number, number]]>, Array<[[number, number], [number, number]]>, Array<[[number, number], [number, number]]>], 
/**
 * The rebate outside it clips in the RAW: the scan was made too bright (§4).
 */
baseClips: boolean, } | { "type": "neutralSampled", scan: ScanId, variant: VariantId, frame: FrameId, n: [number, number, number], apply: boolean, } | { "type": "baseSampled", scan: ScanId, variant: VariantId, frame: FrameId, on: Surface, base: [number, number, number] | null, apply: boolean, } | { "type": "flatsChecked", flats: Array<FlatCheck>, } | { "type": "flatsFound", flats: Array<FlatFound>, } | { "type": "importFlatChecked", rev: number, check: FlatReport, } | { "type": "destinationChecked", folder: string, writable: boolean, existing: Array<string>, } | { "type": "exportFrameStarted", job: number, frame: FrameId, } | { "type": "exportFrameEnded", job: number, frame: FrameId, outcome: FrameOutcome, };

export type FailedFrame = { number: number, name: string, reason: ExportFailure, };

/**
 * For the UI to word (NFR-REL-03); what the system said is in the log (FR-HELP-04).
 */
export type FileProblem = "notFound" | "noPermission" | "diskFull" | "readOnly" | "notRaw" | "other";

export type FilmSize = "35mm" | "120";

export type FilmType = "c41" | "bw";

export type FilterValues = { stocks: Array<StockValue>, cameras: Array<string>, 
/**
 * Newest first.
 */
years: Array<number>, };

export type Filters = { process: Process | null, format: FilmSize | null, status: Status | null, 
/**
 * A stock ID.
 */
stock: string | null, 
/**
 * As the library's rolls name it, whatever the case, accents or spaces at the ends.
 */
camera: string | null, 
/**
 * The year of the first shot date.
 */
year: number | null, };

export type FindStage = { "type": "looking", looked: number, found: number, } | { "type": "found", looked: number, rolls: Array<FoundRoll>, unreadable: Array<UnreadableFound>, adds: number, relinks: number, } | { "type": "adding", folders: number, } | { "type": "added", added: number, relinked: number, rolls: number, left: number, };

/**
 * The search for scans under a folder (FR-LIB-15).
 */
export type FindView = { root: string, stage: FindStage, };

/**
 * Density offsets per channel added to the frame's Lo and Hi by hand (FR-ADJ-03).
 */
export type FineTune = { black: [number, number, number], white: [number, number, number], 
/**
 * The three channels move together.
 */
linked: boolean, };

export type FlatCheck = { flat: string, state: FlatState, };

export type FlatChoice = "suggested" | "file" | "none";

/**
 * A scan's flat-field file found at one of its [`FlatGuess`]'s places.
 */
export type FlatFound = { scan: ScanId, at: string, };

export type FlatFrom = "folder" | "setup";

/**
 * A flat-field file as its setup names it, and where else it may be, likeliest first.
 */
export type FlatGuess = { scan: ScanId, flat: string, places: Array<string>, };

export type FlatReport = { "type": "checked", warnings: Array<FlatWarning>, peak: number, camera: string | null, } | { "type": "refused", error: CommandError, };

export type FlatState = { "type": "found" } | { "type": "ok" } | { "type": "warned", warnings: Array<FlatWarning>, } | { "type": "missing" };

/**
 * FR-LENS-03's warnings: they never block conversion.
 */
export type FlatWarning = { "type": "clipped", fraction: number, } | { "type": "underexposed", brightest: number, } | { "type": "cameraMismatch", flat: string, roll: string, } | { "type": "orientationMismatch", flat: [number, number], roll: [number, number], } | { "type": "sizeMismatch", flat: [number, number], roll: [number, number], };

export type FolderCheck = { scan: ScanId, 
/**
 * The folder looked at: one the scan has left since, relinked, says nothing of it.
 */
folder: string, 
/**
 * None while it's there; else the topmost folder of its path that's gone (FR-LIB-11).
 */
gone: string | null, 
/**
 * Another scan's means it isn't this scan's folder any more; with none, its RAW files say (FR-LIB-11).
 */
holds: ScanId | null, 
/**
 * What a read scan's frames are matched to again (FR-DATA-07); `None` when not listed.
 */
files: Array<RawFile> | null, };

export type FolderImport = { path: string, 
/**
 * In any order; the setup's flat-field among them if in the folder.
 */
files: Array<RawFile>, target: ImportTarget, setup: SetupDraft | null, 
/**
 * The recipe a new scan's first variant starts with, by name (FR-ADJ-06).
 */
recipe: string | null, scanDate: IsoDate | null, state: FolderState, 
/**
 * As the person chose (FR-IMP-09); none when the folder had none when listed.
 */
settings: SettingsChoice | null, 
/**
 * When starting over: set aside before the folder is imported as new, and `state` is fresh.
 */
aside: FolderSettings | null, 
/**
 * A new scan starts turned 180° (FR-GEO-12); one kept keeps its own.
 */
upsideDown: boolean, };

export type FolderListing = { path: string, 
/**
 * In frame order (FR-IMP-01), the flat-field included.
 */
files: Array<string>, camera: string | null, captured: CaptureWindow | null, 
/**
 * The scan date it suggests (FR-LIB-05): its first capture's day.
 */
scanDate: IsoDate | null, 
/**
 * A file that looks like a flat-field, offered as the scan's flat (FR-IMP-06).
 */
flatField: string | null, 
/**
 * When the scanning camera exposed the frames differently (FR-IMP-10); `None` when not.
 */
variedExposure: ExposureRange | null, 
/**
 * Read without changing anything (FR-IMP-09); none when it has none.
 */
settings: FoundSettings | null, 
/**
 * The main one first; none when it has none, or when they can't be imported nor moved.
 */
answers: Array<SettingsAnswer>, 
/**
 * `<.halid>.<name>` beside its RAW files; none when they can't be set aside.
 */
setAsideAs: string | null, 
/**
 * Its parent's folders that hold RAW files, its own among them, by name (FR-IMP-01).
 */
beside: Array<Neighbour>, };

export type FolderReading = { path: string, 
/**
 * How many RAW files it holds, and how many of them have been read.
 */
files: number, read: number, };

export type FolderSettings = { "type": "saved", scan: ScanBrief, saved: number | null, } | { "type": "unreadable", problem: StateProblem, };

export type FolderState = { "type": "fresh" } | { "type": "saved", scan: ExistingScan, } | { "type": "unreadable", problem: StateProblem, };

export type FolderToCheck = { scan: ScanId, folder: string, 
/**
 * What the folder's RAW files are matched to; `None` for a scan the core hasn't read.
 */
frames: Array<ScanFrame> | null, };

export type Format = "35mm" | "half-frame" | "6x4.5" | "6x6" | "6x7" | "6x9" | { "other": number };

export type FormatInfo = { format: Format, framesPerStrip: number, filmSize: FilmSize | null, 
/**
 * Width over height of a frame as it lies in a horizontal strip.
 */
aspect: number | null, sprockets: boolean, };

export type FoundBlank = { frame: FrameId, 
/**
 * `None`: not blank.
 */
blank: Blank | null, };

export type FoundFolder = { path: string, files: Array<RawFile>, state: FolderState, };

/**
 * Its scans in path order; the rolls in the order their first scan was found.
 */
export type FoundRoll = { 
/**
 * None for an M0 folder's, which becomes a roll of its own.
 */
roll: RollId | null, 
/**
 * The library's name for it, or the one its first scan carries.
 */
name: string, inLibrary: boolean, scans: Array<FoundScanView>, };

export type FoundScan = { scan: ScanId, folder: FoundFolder, };

export type FoundScanView = { path: string, frames: number, scanned: IsoDate | null, 
/**
 * When its settings were last saved, in seconds since 1970 (UTC).
 */
saved: number | null, verdict: FoundVerdict, };

/**
 * The core's reading of [`FolderSettings`] against the library (FR-IMP-09).
 */
export type FoundSettings = { "type": "saved", scan: ScanBrief, saved: number | null, } | { "type": "inLibrary", roll: RollId, scan: ScanId, } | { "type": "damaged", problem: StateProblem, } | { "type": "blocked", problem: StateProblem, };

export type FoundVerdict = { "type": "add" } | { "type": "relink", from: string, } | { "type": "inLibrary" } | { "type": "elsewhereInLibrary", at: string, } | { "type": "copy", of: string, };

export type FrameEdit = { state: FrameState, lab: LabCorrection, 
/**
 * `None` is Auto, as the variant's levels mode says; `Some` is Locked (FR-LVL-03).
 */
levels: Levels | null, fineTune: FineTune, geometry: Geometry, skipBy: SkipBy, };

/**
 * Unique within its scan: `f` and its 1-based index in file order (`f012`).
 */
export type FrameId = string;

/**
 * Where a frame's overlays sit in the UI's images (§9.4), normalised 0–1 to each.
 */
export type FrameLayout = { 
/**
 * The capture view's size, in full-resolution pixels.
 */
captureSize: [number, number], 
/**
 * The frame's corners in the capture view, TL, TR, BR, BL.
 */
corners: [[number, number], [number, number], [number, number], [number, number]], 
/**
 * Where the base eyedropper starts, in the capture view (FR-CONV-03).
 */
baseProbe: Crop, 
/**
 * Detection's corners, for "Detect frame again"; `None` before it ran or with no film.
 */
detected: [[number, number], [number, number], [number, number], [number, number]] | null, 
/**
 * Detection's candidate sides, which corners moved by hand snap to (FR-GEO-09).
 */
edges: [Array<[[number, number], [number, number]]>, Array<[[number, number], [number, number]]>, Array<[[number, number], [number, number]]>, Array<[[number, number], [number, number]]>], 
/**
 * The frame view's size: straightened, uncropped, turned; in full-resolution pixels.
 */
frameSize: [number, number], 
/**
 * The crop, in the frame view.
 */
crop: Crop, 
/**
 * The straightened frame's outline, TL, TR, BR, BL: a crop stays inside it.
 */
picture: [[number, number], [number, number], [number, number], [number, number]], 
/**
 * The output's size in full-resolution pixels.
 */
outputSize: [number, number], turn: ViewTurn, };

export type FrameOutcome = { "type": "written", path: string, renamed: boolean, } | { "type": "replaced", path: string, } | { "type": "skipped", path: string, } | { "type": "failed", reason: ExportFailure, } | { "type": "cancelled" };

export type FrameProblem = { "type": "unreadable", problem: FileProblem, } | { "type": "notRendered", problem: FileProblem, };

export type FrameState = "auto" | "corrected" | "accepted" | "skipped";

export type FrameView = { id: FrameId, 
/**
 * Frame number in file order, from 1.
 */
index: number, file: string, edit: FrameEdit, 
/**
 * `edit.lab` in the user's step convention (FR-LAB-05); the edit itself is in print density.
 */
steps: LabCorrection, 
/**
 * Bumped on every change, so previews know when to update (§9.4).
 */
rev: number, canUndo: boolean, canRedo: boolean, stats: RenderStats | null, 
/**
 * What its latest render's tone says, and the steps to try in the user's convention.
 */
verdict: Verdict | null, 
/**
 * Where its overlays sit in the UI's views, once a render has said its capture's size.
 */
layout: FrameLayout | null, 
/**
 * Its stage 5 density as a digest: GPU previews fetch it again when it changes (§9.4).
 */
density: string, controls: { [key in Control]?: ControlValue }, 
/**
 * Its RAW file is gone, nor found renamed: the frame keeps its settings (FR-DATA-07).
 */
missing: boolean, problem: FrameProblem | null, };

/**
 * Per-frame geometry, as stored in a variant file (§9.6).
 */
export type Geometry = { 
/**
 * On the capture; `None`: the whole capture, until detected or placed (FR-GEO-01).
 */
corners: Corners | null, perspective: Perspective, 
/**
 * Degrees clockwise, ±10, before the flip, so a flip never tilts it (FR-GEO-04).
 */
straighten: number, 
/**
 * In the straightened frame; `None`: the largest at the format's aspect (FR-GEO-02).
 */
crop: Crop | null, 
/**
 * Quarter turns clockwise, before the flip; taken mod 4 (FR-GEO-03).
 */
rotate90: number, 
/**
 * Left to right as shown, after `rotate90`; on a mirrored scan it undoes the scan's flip.
 */
flip: boolean, 
/**
 * Its placed corners teach its run of the roll the frame's size (FR-GEO-11).
 */
teaches?: boolean, };

export type GonePlace = { 
/**
 * The topmost folder of their scans' paths that's gone.
 */
path: string, 
/**
 * The drive's name ("ARCHIVE-02", "E:") when it's a drive's own folder.
 */
drive: string | null, 
/**
 * In the library's order.
 */
rolls: Array<RollId>, };

/**
 * A scan whose folder is gone, and the topmost folder of its path that is: a drive's own, when the drive isn't connected.
 */
export type GoneScan = { scan: ScanId, gone: string, };

export type GpuPatch = { density: Array<number>, look: Array<number>, };

export type GpuReport = { "type": "unavailable", reason: string, } | { "type": "selfTest", renderer: string, ms: number, c41: Array<number>, bw: Array<number>, } | { "type": "lost" };

export type GpuStatus = { "type": "untested" } | { "type": "unavailable", reason: string, } | { "type": "tested", renderer: string, ms: number, mean: number, max: number, passed: boolean, } | { "type": "lost" };

/**
 * A file already there is never overwritten silently (FR-EXP-04).
 */
export type IfExists = "keepBoth" | "skip" | "replace";

export type ImportPatch = { 
/**
 * Another setup: the film's side follows it again, unless `mirrored` says.
 */
setup?: string, flat?: FlatChoice, 
/**
 * A file picked: it becomes the flat-field.
 */
flatFile?: string, mirrored?: boolean, };

export type ImportSetup = { 
/**
 * The library's of that name, or a new one; none: the last used setup's.
 */
setup: string | null, flat: FlatChoice, 
/**
 * The file "Choose another file…" picked, kept while another choice is made.
 */
flatFile: string | null, 
/**
 * The film faced the camera emulsion side (FR-GEO-03); none: as the setup has it.
 */
mirrored: boolean | null, };

export type ImportTarget = { "type": "newRoll", meta: RollMeta, } | { "type": "existingRoll", roll: RollId, };

export type ImportView = { chosen: ImportSetup, 
/**
 * The one chosen, or the last used setup's; empty when the library has none yet.
 */
setup: string, 
/**
 * When none is typed: "Nikon Z 6II setup" after the folder's camera, or "Scan setup".
 */
newName: string, 
/**
 * The setup as the scan will have it, flat and side chosen; none for a new setup's name.
 */
copy: ScanSetup | null, 
/**
 * The folder's own, when one of its files looks like one (FR-IMP-02), or else the setup's.
 */
suggested: SuggestedFlat | null, flat: string | null, 
/**
 * Whether its frames come out flipped back (FR-GEO-03), as chosen or as the setup's do.
 */
mirrored: boolean, 
/**
 * The folder's RAW files but the flat-field it uses, in frame order.
 */
frames: Array<string>, 
/**
 * Once the shell has checked it ([`Command::CheckImportFlat`]).
 */
check: FlatReport | null, 
/**
 * What a new roll's format starts as (FR-LIB-04, -06): the last roll's, or 35mm for the library's first.
 */
format: Format, 
/**
 * The roll it's from: the one added to the library last; none when it's the default.
 */
formatFrom: RollId | null, };

/**
 * What the core starts from: the files the shell read at start-up.
 */
export type Init = { library: LibraryFile, customStocks: Array<Stock>, setups: Array<ScanSetup>, recipes: Array<Recipe>, recipeByStock: { [key in string]: string }, exportPresets: Array<ExportPreset>, preferences: Preferences, keymap: Array<KeyOverride>, };

export type Input = { "kind": "command", "input": Command } | { "kind": "fact", "input": Fact };

/**
 * A valid proleptic Gregorian date, stored as `YYYY-MM-DD`.
 */
export type IsoDate = string;

/**
 * Local time, as cameras record it (EXIF has no time zone); stored as `YYYY-MM-DDTHH:MM:SS`.
 */
export type IsoDateTime = string;

export type JobState = { "type": "running" } | { "type": "waiting", place: number, } | { "type": "done" } | { "type": "cancelled" };

/**
 * The queue's titles, taken when the job starts.
 */
export type JobTitle = { roll: RollId, rollName: string, scanNumber: number, variantName: string, destination: string, settings: ExportSettings, greyscale: boolean, };

export type JobView = { job: number, title: JobTitle, state: JobState, 
/**
 * False for a job cancelled while it waited.
 */
started: boolean, total: number, 
/**
 * Frames finished, whatever their outcome.
 */
finished: number, writing: Array<Writing>, 
/**
 * New files, `kept_both` and `replaced` among them.
 */
written: number, keptBoth: number, replaced: number, skipped: number, cancelled: number, failed: Array<FailedFrame>, 
/**
 * The frames a finished job didn't write, failed or cancelled, that [`Queue::retry`] would export; 0 once it has, and for one that never started.
 */
retry: number, };

export type JsonValue = number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null;

/**
 * `keymap.json` (FR-DATA-06), and the format of a key map exported or imported.
 */
export type KeyMapFile = { schemaVersion: number, overrides: Array<KeyOverride>, };

/**
 * One of a preset's actions (command, arguments, scope) bound to other keys.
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
 * What a step is worth in the render: a user preference (FR-DATA-06), not per-roll state.
 */
export type LabConfig = { 
/**
 * Print density per D step at mid-grey, `s_D`.
 */
stepDensity: number, 
/**
 * Print density per C/M/Y step at mid-grey, in its channel, `s_col`.
 */
stepColor: number, 
/**
 * Factor on the print curve's slope at mid-grey per K step.
 */
stepContrast: number, 
/**
 * Saturation per S step, `s_S`.
 */
stepSaturation: number, };

export type LabControl = "d" | "c" | "m" | "y" | "k" | "s";

/**
 * Steps from the auto result: 0 is as auto-corrected.
 */
export type LabCorrection = { d: number, c: number, m: number, y: number, k: number, 
/**
 * Files from before saturation have none: 0.
 */
s: number, };

/**
 * Black and white points in negative density; B&W stores its one channel in all three.
 */
export type Levels = { lo: [number, number, number], hi: [number, number, number], };

export type LevelsMode = "roll" | "frame";

export type LevelsSettings = { mode: LevelsMode, clipLow: number, clipHigh: number, 
/**
 * Last computed roll-wide levels.
 */
roll: Levels | null, };

/**
 * `library.json` (FR-LIB-02).
 */
export type LibraryFile = { schemaVersion: number, rolls: Array<RollEntry>, 
/**
 * Flats "Locate…" found elsewhere: the path a setup names → where the file is (FR-LIB-11).
 */
locatedFlats?: { [key in string]: string }, };

/**
 * The next `rolls` of the view fall in this month (FR-LIB-14).
 */
export type LibraryMonth = { 
/**
 * None for the rolls without the date, which come last.
 */
month: YearMonth | null, rolls: number, };

export type LibraryQuery = { 
/**
 * Every word must appear in the name, stock, camera, lens or notes, case and accents aside.
 */
search: string, filters: Filters, sort: Sort, };

export type LibraryView = { query: LibraryQuery, rolls: Array<RollId>, 
/**
 * The months the rolls fall under (FR-LIB-14); none for the sorts not by a date.
 */
months: Array<LibraryMonth> | null, 
/**
 * Rolls whose name says their stock already: their rows leave it out (FR-LIB-01).
 */
stockNamed: Array<RollId>, 
/**
 * Rolls shot the same day as one from another camera: their rows name the camera (FR-LIB-01).
 */
cameraShown: Array<RollId>, 
/**
 * Rolls shot the same day as another, with their place among that day's rolls of the whole library (FR-LIB-08).
 */
dayPlace: { [key in RollId]: DayPlace }, 
/**
 * Of the whole library, as a page may show a roll filtered out (FR-LIB-11).
 */
offline: Array<RollId>, 
/**
 * Rolls in progress, of the whole library: the header counts them, whatever the filters (FR-LIB-10).
 */
inProgress: number, 
/**
 * Offline rolls said once, by the place they went with: a drive not connected, or a folder gone with more than one roll (FR-LIB-11).
 */
gone: Array<GonePlace>, values: FilterValues, };

export type NameField = { "type": "camera" } | { "type": "lens", camera: string, };

export type NamePreview = { tokens: Array<TokenValue>, 
/**
 * Extension included; none when the template fails.
 */
name: string | null, error: TemplateError | null, 
/**
 * The destination (FR-EXP-10); none while "A folder…" has none. Whether it can be written to: [`crate::Event::Destination`].
 */
destination: string | null, };

export type Neighbour = { path: string, 
/**
 * How many RAW files it holds.
 */
files: number, };

export type NeutralAxis = { offset: [number, number, number], slope: [number, number, number], };

/**
 * What opening a scan asks about: `SetScanSetup` takes it, `KeepScanSetup` keeps the copy.
 */
export type NewerSetup = { setup: string, name: string, changes: Array<SetupChange>, };

export type Offer = { offer: ExportOffer, count: number, 
/**
 * Its files already in the destination: what happens to them is the settings' `if_exists`.
 */
existing: number, };

/**
 * What an undo or redo may take; without it, the newest change (FR-LAB-11).
 */
export type Only = { "run": RunId } | "decision";

export type Op = { "type": "set", value: ControlValue, } | { "type": "nudge", direction: Direction, coarse: boolean, } | { "type": "cycle", direction: Direction, } | { "type": "reset" };

export type Outcome = { "status": "ok", "value": Reply } | { "status": "error", "value": CommandError };

export type Output = { response: Response, batch: Batch, effects: Array<Effect>, };

/**
 * Export colour spaces (FR-EXP-02).
 */
export type OutputSpace = "srgb" | "adobergb" | "prophoto";

/**
 * The part of the settings the files depend on: a job keeps the one it started with.
 */
export type OutputSpec = { format: ExportFormat, compression: TiffCompression, quality: number, space: OutputSpace, 
/**
 * None for full size; never enlarged.
 */
longEdge: number | null, };

/**
 * What pasting copies (FR-ROLL-02); the crop and the corners are never pasted.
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
 * Shift's multiplier and the sign conventions (FR-LAB-04, -05).
 */
steps: StepConvention, keys: KeyPreset, preview: PreviewRendering, before: BeforeShows, theme: Theme, uiScale: UiScale, 
/**
 * The roll as film under Edit's picture (FR-LAB-01).
 */
editFilmstrip: boolean, export: ExportSettings, 
/**
 * Chosen last, by name (FR-EXP-08); the settings may have changed since.
 */
exportPreset: string | null, welcomeSeen: boolean, 
/**
 * Blank frames and fogged leader start as skipped (FR-LAB-19).
 */
skipBlanks: boolean, 
/**
 * Corners placed by hand teach their run of the roll (FR-GEO-11).
 */
teachFromPlaced: boolean, 
/**
 * Off by default: off, the app makes no requests (NFR-PRIV-01).
 */
checkUpdates: boolean, 
/**
 * A newer version shows what's new in it, once (NFR-DIST-02).
 */
lastVersion: string | null, };

/**
 * `preferences.json`.
 */
export type PreferencesFile = { schemaVersion: number, preferences: Preferences, };

/**
 * Where previews render (FR-VIEW-05): Edit's frame on the GPU, or JPEGs from the CPU.
 */
export type PreviewMode = { gpu: boolean, 
/**
 * On the CPU though the setting asks for the GPU: the header says CPU PREVIEW.
 */
fallback: boolean, status: GpuStatus, };

export type PreviewRendering = "auto" | "gpu" | "cpu";

export type Process = "c41" | "bw" | "ecn2";

export type RawFile = { name: string, identity: RawIdentity, };

/**
 * A RAW file in a folder to import, its metadata only (FR-IMP-02).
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
 * From its EXIF; `None` when that doesn't record the time.
 */
exposure: Exposure | null, 
/**
 * Distance from an even frame (`halid_core::flatfield::unevenness`); `None` when unknown.
 */
unevenness: number | null, };

/**
 * Tells a RAW file apart from the others, whatever it's called (FR-DATA-07).
 */
export type RawIdentity = { size: number, captured: IsoDateTime | null, };

export type Recipe = { 
/**
 * Unique in the library.
 */
name: string, steps: LabCorrection, };

export type RecipePatch = { name?: string, 
/**
 * An open frame whose steps it takes, as `CreateRecipe` does.
 */
from?: FrameId, };

/**
 * `recipes.json` (FR-ADJ-06).
 */
export type RecipesFile = { schemaVersion: number, recipes: Array<Recipe>, 
/**
 * Stock ID → the recipe last used with it, which an import of that stock starts with.
 */
byStock: { [key in string]: string }, };

/**
 * A step to try, in the user's convention (FR-LAB-05): the UI names its key from the key map.
 */
export type Remedy = { control: LabControl, direction: Direction, effect: StepEffect, };

export type RemoveTarget = { "type": "roll", roll: RollId, } | { "type": "scan", scan: ScanId, };

export type RenderFrame = { frame: FrameId, 
/**
 * Frame number in file order, from 1.
 */
index: number, file: string, rev: number, edit: FrameEdit, 
/**
 * Its rendered look's digest: what names its cached thumbnail.
 */
look: string, };

/**
 * Computed in Rust on a subsample (§9.4).
 */
export type RenderStats = { 
/**
 * Per output channel, equal bins over the encoded range; end bins exclude clipped pixels.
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
 * The levels the render used, which locking takes (FR-LVL-03); none for the negative view.
 */
levels: Levels | null, 
/**
 * The levels in use with the fine-tune on top, which Edit's levels view marks.
 */
points: Levels | null, 
/**
 * Per channel, of the uncorrected density, 0 to 2.2 D: what Edit's levels view draws on.
 */
density: Array<Array<number>>, };

export type Reply = { "type": "done" } | { "type": "rollUpdated", 
/**
 * A new aspect: every frame renders with its crop at it.
 */
reformatted: boolean, 
/**
 * The variants that moved to `film_type`, the new stock's, from the old one's.
 */
moved: number, filmType: FilmType, } | { "type": "opened", newerSetup: NewerSetup | null, } | { "type": "catalog", formats: Array<FormatInfo>, stocks: Array<CatalogStock>, rawExtensions: Array<string>, controls: Array<ControlSpec>, tokens: Array<TokenSpec>, } | { "type": "rollName", name: string, 
/**
 * Its order among the rolls shot that day, when there are others.
 */
seq: number | null, 
/**
 * Only the stand-in, "Roll": nothing about the roll names it yet (FR-LIB-06).
 */
bare: boolean, } | { "type": "suggestions", names: Array<string>, } | { "type": "stock", stock: Stock, } | { "type": "flatChecked", warnings: Array<FlatWarning>, peak: number, camera: string | null, } | { "type": "scanCamera", camera: string | null, } | { "type": "imported", roll: RollId, scan: ScanId, } | { "type": "pending" } | { "type": "earlierSettings", earlier: Array<EarlierSettings>, } | { "type": "broughtBack", roll: RollId, scan: ScanId, setAside: string | null, } | { "type": "relinked", scan: ScanId, others: Array<ScanId>, wroteState: boolean, } | { "type": "neutralPicked", steps: LabCorrection, } | { "type": "baseProbed", on: Surface, base: [number, number, number] | null, } | { "type": "crop", crop: Crop, turn: ViewTurn, } | { "type": "corners", corners: [[number, number], [number, number], [number, number], [number, number]], } | { "type": "variantCreated", variant: VariantId, } | { "type": "variantRestored", scan: ScanId, variant: VariantId, } | { "type": "variantDeleted", scan: ScanId, variant: VariantId, } | { "type": "setupChanges", changes: Array<SetupChange>, } | { "type": "removal", pick: Pick | null, } | { "type": "nothing" } | { "type": "stepped", frame: FrameId, frames: Array<number>, change: Change, } | { "type": "changed", frames: number, } | { "type": "gpuFixtures", c41: GpuPatch, bw: GpuPatch, } | { "type": "setup", setup: ScanSetup, } | { "type": "recipe", recipe: Recipe, } | { "type": "exportPreset", preset: ExportPreset, } | { "type": "variant", variant: VariantView, } | { "type": "namePreview", preview: NamePreview, } | { "type": "exportPlan", plan: ExportPlan, } | { "type": "exportStarted", job: number, } | { "type": "keyMap", overrides: Array<KeyOverride>, };

export type Response = { 
/**
 * The batch this input produced; the UI has caught up once it applied it.
 */
seq: number, outcome: Outcome, };

/**
 * Its metadata is the working copy, written back to an offline scan when it returns (§9.6).
 */
export type RollEntry = { scans: Array<ScanEntry>, pick: Pick | null, id: RollId, 
/**
 * Defaults to the stock and shot date, e.g. "Portra 400 · Aug 2026" (FR-LIB-06).
 */
name: string, stock: Stock | null, format: Format, shot: ShotDates, 
/**
 * Order among the rolls shot on the same day, from 1.
 */
seq?: number, 
/**
 * The film camera (FR-LIB-06), not the scanning one.
 */
camera: string, lens: string, notes: string, };

export type RollId = string;

/**
 * The library index holds the working copy; every scan's `scan.json` a copy (FR-LIB-12).
 */
export type RollMeta = { id: RollId, 
/**
 * Defaults to the stock and shot date, e.g. "Portra 400 · Aug 2026" (FR-LIB-06).
 */
name: string, stock: Stock | null, format: Format, shot: ShotDates, 
/**
 * Order among the rolls shot on the same day, from 1.
 */
seq?: number, 
/**
 * The film camera (FR-LIB-06), not the scanning one.
 */
camera: string, lens: string, notes: string, };

/**
 * A field left out stays; for `stock` and `seq`, `null` clears it.
 */
export type RollPatch = { name?: string, stock?: Stock | null, format?: Format, shot?: ShotDates, seq?: number | null, camera?: string, lens?: string, notes?: string, };

/**
 * A run of changes, as the UI numbers it: one step to undo (FR-LAB-11).
 */
export type RunId = number;

export type SampleJob = { scan: ScanId, variant: VariantId, source: Source, look: VariantLook, lab: LabConfig, frame: RenderFrame, };

export type SampleProblem = { "type": "notAnalysed" } | { "type": "unreadable", problem: FileProblem, } | { "type": "emptyRegion" };

export type SaveProblem = { "type": "file", problem: FileProblem, } | { "type": "newer", found: number, supported: number, } | { "type": "folderGone" };

export type SavedIds = { roll: RollId, scan: ScanId, };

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
 * What the scan renders with: editing the library's setup never changes it (FR-LENS-02).
 */
setup: ScanSetup | null, 
/**
 * Loaded upside down: every frame turns a half turn (FR-GEO-12).
 */
upsideDown?: boolean, 
/**
 * In file order.
 */
frames: Array<ScanFrame>, };

/**
 * A folder of RAW files without saved state has only its files' count.
 */
export type ScanBrief = { roll: string | null, scan: ScanId | null, files: number, scanned: IsoDate | null, };

/**
 * Where a scan's folder was last seen, and what it held then.
 */
export type ScanEntry = { id: ScanId, path: string, 
/**
 * A cache, so offline scans still show their progress (FR-LIB-11); the folder stays the truth.
 */
summary?: ScanSummary, };

/**
 * `<scan>/.halid/scan.json`, with its roll's metadata so the folder describes itself (FR-LIB-12).
 */
export type ScanFile = { schemaVersion: number, scan: Scan, roll: RollMeta, };

export type ScanFrame = { id: FrameId, 
/**
 * The RAW file's name, inside the scan folder.
 */
file: string, 
/**
 * Frame number in file order, from 1.
 */
index: number, 
/**
 * How the file is found again after it's renamed (FR-DATA-07).
 */
identity?: RawIdentity, };

export type ScanId = string;

/**
 * What stage 3 needs from the scan rather than the frame.
 */
export type ScanOptics = { 
/**
 * `r` (of the half-diagonal) is captured at `r·(1 + k1·r²)`; + is pincushion (FR-LENS-05).
 */
k1: number, 
/**
 * Width over height as it lies in the strip; `None`: the frame's own (FR-LIB-04).
 */
aspect: number | null, 
/**
 * Captures mirror the film, so outputs flip back; left out when off, keeping digests (§9.4).
 */
mirrored?: boolean, 
/**
 * Captures turned a half turn, so outputs turn back, under the frame's own turns (FR-GEO-12).
 */
upsideDown?: boolean, };

/**
 * Its `id` is random, as a scan's is, because it travels with their folders (§9.6).
 */
export type ScanSetup = { id: string, name: string, 
/**
 * Path to the flat-field RAW.
 */
flatField: string | null, lens: string | null, magnification: number | null, 
/**
 * Radial distortion (FR-LENS-05); 0 is none.
 */
k1: number, 
/**
 * Film loaded emulsion side to the camera: every frame is flipped back (FR-GEO-03).
 */
mirrored: boolean, 
/**
 * Times its flat-field, k1 or mirror was changed (FR-LENS-02); a scan's copy has its setup's.
 */
edits: number, };

export type ScanSnapshot = { roll: RollId, scan: Scan, variant: VariantView, 
/**
 * In frame order.
 */
frames: Array<FrameView>, framesPerStrip: number, offline: boolean, keptAt: string | null, };

export type ScanSummary = { scanDate: IsoDate | null, scanSetupId: string | null, 
/**
 * The scan's own copy (FR-LENS-02), shown offline too.
 */
setup?: ScanSetup, frames: Array<FrameId>, variants: Array<VariantSummary>, };

export type ScanToLoad = { scan: ScanId, folder: string, };

export type Scope = "variant" | "frame" | "preferences";

export type SettingsAnswer = "keep" | "startOver" | "openRoll" | "newVariant";

/**
 * The person's answer, when an import asked (FR-IMP-09).
 */
export type SettingsChoice = "keep" | "startOver";

/**
 * A folder the search found with saved settings (FR-LIB-15), read without changing anything.
 */
export type SettingsFound = { path: string, 
/**
 * None when they can't be read, or for an M0 folder: its IDs are made when it's first read.
 */
ids: SavedIds | null, settings: FolderSettings, };

export type SetupChange = { "type": "mirrored", now: boolean, } | { "type": "flatField", now: string | null, } | { "type": "distortion" };

/**
 * The core reuses the setup with this name and flat-field, or saves a new one (FR-IMP-06).
 */
export type SetupDraft = { name: string, flat: string | null, 
/**
 * The film faced the camera emulsion side (FR-GEO-03); `None` keeps the setup's.
 */
mirrored: boolean | null, };

/**
 * Fields left out stay; an empty lens, or a magnification of 0, is none.
 */
export type SetupPatch = { name?: string, lens?: string, magnification?: number, k1?: number, mirrored?: boolean, };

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
 * The newest scan's folder, which a new flat-field is checked against.
 */
folder: string | null, id: string, name: string, 
/**
 * Path to the flat-field RAW.
 */
flatField: string | null, lens: string | null, magnification: number | null, 
/**
 * Radial distortion (FR-LENS-05); 0 is none.
 */
k1: number, 
/**
 * Film loaded emulsion side to the camera: every frame is flipped back (FR-GEO-03).
 */
mirrored: boolean, 
/**
 * Times its flat-field, k1 or mirror was changed (FR-LENS-02); a scan's copy has its setup's.
 */
edits: number, };

/**
 * `setups.json` (FR-LENS-02).
 */
export type SetupsFile = { schemaVersion: number, setups: Array<ScanSetup>, };

/**
 * A single day (`start` only) or a range (FR-LIB-05).
 */
export type ShotDates = { start?: IsoDate, end?: IsoDate, };

/**
 * Who decided whether a frame is skipped (FR-LAB-19).
 */
export type SkipBy = "nobody" | { "app": Blank } | "operator";

/**
 * Ties go by shot date, newest first, then by the order within the day, latest first.
 */
export type Sort = "shot" | "scan" | "stock" | "name";

export type Source = { folder: string, flat: string | null, 
/**
 * The setup's k1 and mirror, and the roll's format, for stage 3.
 */
optics: ScanOptics, };

export type Span = { least: number, most: number, };

/**
 * A file's content as the shell tells it apart (FR-DATA-09): equal while the file is unchanged.
 */
export type Stamp = string;

/**
 * A scan's files as they were read or written: what tells a change made elsewhere.
 */
export type Stamps = { scan: Stamp | null, variants: { [key in VariantId]: Stamp }, };

export type StateProblem = { "type": "newer", file: string, found: number, supported: number, } | { "type": "damaged", file: string, } | { "type": "unreadable", file: string, problem: FileProblem, };

/**
 * Three questions, not one: an offline roll is also in progress or done.
 */
export type Status = "inProgress" | "done" | "offline";

/**
 * How keys and readouts show steps; never the render, so a scan looks the same to all.
 */
export type StepConvention = { 
/**
 * Steps per keypress with Shift.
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

export type StepEffect = "lighter" | "darker" | "lessContrast";

/**
 * A roll's copy, so its scan folders still describe themselves in another library (§9.6).
 */
export type Stock = { 
/**
 * A catalog ID (`kodak-portra-400`), or `custom-` and a slug of the name.
 */
id: string, name: string, process: Process, iso?: number, };

/**
 * The axis of a stock's rolls scanned with one setup (FR-LVL-07).
 */
export type StockAxis = { stock: string, setup: string, axis: NeutralAxis, };

export type StockValue = { id: string, name: string, };

/**
 * `stocks.json`: custom stocks (FR-LIB-03).
 */
export type StocksFile = { schemaVersion: number, stocks: Array<Stock>, };

/**
 * Where the operator was, restored on reopen (FR-DATA-04).
 */
export type StripState = { 
/**
 * File order, from 1.
 */
activeFrame: number, };

export type SuggestedFlat = { path: string, from: FlatFrom, };

export type Suggestion = { "type": "flipScan", scan: ScanId, };

/**
 * What a region of a capture lies on (FR-GEO-05, FR-CONV-03).
 */
export type Surface = "rebate" | "image" | "hole" | "holder";

/**
 * What's wrong with a template, and where: characters `start..end`.
 */
export type TemplateError = { problem: TemplateProblem, start: number, end: number, };

export type TemplateProblem = { "type": "unknownToken", name: string, suggestion: Token | null, } | { "type": "unclosed" } | { "type": "strayClose" } | { "type": "widthOnText", token: Token, } | { "type": "badWidth", token: Token, } | { "type": "empty" };

export type Theme = "auto" | "standard" | "highContrast";

export type Thing = "roll" | "scan" | "variant" | "frame" | "setup" | "recipe" | "exportPreset" | "job" | "earlierSettings";

export type TiffCompression = "deflate" | "none";

export type Token = "original" | "roll" | "stock" | "scan" | "variant" | "frame" | "n" | "shotDate" | "scanDate";

/**
 * Only a number takes a width: `{frame:02}`.
 */
export type TokenKind = "text" | "number";

export type TokenSpec = { token: Token, 
/**
 * As the template writes it, without braces: `shotDate`.
 */
name: string, kind: TokenKind, };

export type TokenValue = { token: Token, value: string, };

/**
 * In the order they're checked: the first that holds is the verdict.
 */
export type Tone = "shadowsClipping" | "highlightsClipping" | "dark" | "bright" | "balanced";

/**
 * Percent, 100 to 200 (NFR-ACC-01).
 */
export type UiScale = number;

export type Unit = "density" | "percent" | "degrees" | "times" | "pixels" | "number";

/**
 * Never written to (NFR-REL-02).
 */
export type UnreadableFound = { path: string, problem: StateProblem, };

export type UnreadableScan = { scan: ScanId, problem: StateProblem, };

export type Variant = { variant: VariantMeta, base: BaseSettings, levels: LevelsSettings, strip: StripState, frames: { [key in FrameId]: FrameEdit }, 
/**
 * The variant's copy of the recipe it uses (FR-ADJ-06).
 */
recipe?: Recipe, 
/**
 * FR-LVL-07: the roll's own, when its last analysis found it clear.
 */
neutralAxis?: NeutralAxis, 
/**
 * FR-LVL-07: its stock's, kept from when its own was unclear, so the scan looks the same in any library.
 */
stockAxis?: StockAxis, };

/**
 * Unique within its scan.
 */
export type VariantId = string;

/**
 * With a frame's own settings, all its render depends on besides the files and preferences.
 */
export type VariantLook = { filmType: FilmType, bwSource: BwSource, base: BaseSettings, levels: LevelsSettings, 
/**
 * Under every frame's own steps (FR-ADJ-06).
 */
recipe?: Recipe, };

export type VariantMeta = { id: VariantId, name: string, 
/**
 * Set from the stock's process at import (FR-IMP-05).
 */
filmType: FilmType, 
/**
 * The channel a B&W frame is made from (FR-CONV-05).
 */
bwSource: BwSource, };

export type VariantSource = { "type": "duplicate", variant: VariantId, } | { "type": "auto" };

export type VariantSummary = { id: VariantId, name: string, filmType: FilmType, 
/**
 * In frame order, for the strips of rolls that aren't open.
 */
states: Array<FrameState>, 
/**
 * Each frame's [`super::variant::VariantLook::digest`]: its thumbnail's name, offline too.
 */
looks: Array<string>, 
/**
 * Its roll's own neutral axis, for its stock's other rolls to learn from (FR-LVL-07).
 */
neutralAxis?: NeutralAxis, };

export type VariantView = { scan: ScanId, meta: VariantMeta, base: BaseSettings, levels: LevelsSettings, strip: StripState, controls: { [key in Control]?: ControlValue }, problem: AnalysisProblem | null, 
/**
 * Its copy of the recipe it uses (FR-ADJ-06), which the header names.
 */
recipe: Recipe | null, 
/**
 * The scan's frames whose rebate clips in the RAW, as detection last found them (§4).
 */
baseClips: number, };

export type Verdict = { tone: Tone, 
/**
 * Each end clips: the histogram's pips.
 */
clipsLow: boolean, clipsHigh: boolean, 
/**
 * The likeliest first; none when balanced.
 */
remedies: Array<Remedy>, };

/**
 * How the frame view is turned and flipped: a box drawn in it is in its coordinates.
 */
export type ViewTurn = { rotate90: number, flip: boolean, };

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
