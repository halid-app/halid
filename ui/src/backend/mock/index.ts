// The mock backend: the real core (halid-state as WebAssembly) on the sample
// disk, with a stand-in for the shell around it (SPEC §9.3). It does what
// halid-engine does with files: loads a scan's folder when a command needs it,
// saves documents, lists folders to import and renders frames, the renders
// with the fake pixels of src/mock. Everything runs at once, so a command's
// batch, and the renders it asked for, are applied before its call returns;
// only an import's reading of its frames takes time, as it does in the app,
// and the reading of a folder to import when `glanceMs` says.
import type {
  Batch,
  CommandError,
  Corners,
  DocRef,
  Effect,
  ExportJob,
  Fact,
  FlatCheck,
  FlatWarning,
  FolderImport,
  FolderListing,
  FolderState,
  FormatInfo,
  FrameId,
  ImportFlatCheck,
  Input,
  Preferences,
  Reply,
  Request,
  Response,
  ScanId,
  Surface,
  VariantId,
} from '../contract.gen';
import { LIBRARY_SCHEMA_VERSION } from '../contract.gen';
import { createBackend, type Backend, type Transport } from '../client';
import { baseName } from '../../lib/paths';
import { CAPTURE, mockCorners, mockEdges, surfaceAt } from '../../mock/capture';
import { FLAT_FILES, PICKED_FLATS, SCAN_CAMERA, seed, UNSURE, type MockFlat } from '../../mock/seed';
import { filesOf, MockDisk, rawFiles, type ScanFolder } from './disk';
import { captureOf, mockRenderer } from './previews';
import { loadCore, type WasmCore } from './wasm';

/** Any other RAW file, as a flat-field: a good one. */
const GOOD_FLAT: MockFlat = { peak: 0.72, warnings: [] };

/** A warning about a flat's exposure, not about how it matches the scans. */
const exposure = (w: FlatWarning) => w.type === 'clipped' || w.type === 'underexposed';

/**
 * A flat-field file on the sample disk, as the shell checks it: missing, or
 * how it's exposed, with every warning when it's checked against a
 * folder's scans and its exposure's alone when it isn't.
 */
function flatOn(path: string, againstScans: boolean): MockFlat | 'missing' {
  const flat = FLAT_FILES[path] ?? GOOD_FLAT;
  if (flat === 'missing' || againstScans) return flat;
  return { ...flat, warnings: flat.warnings.filter(exposure) };
}

/** A scan's folder, read: what the core is told. */
const scanLoaded = (scan: ScanId, folder: ScanFolder): Input => ({
  kind: 'fact',
  input: {
    type: 'scanLoaded',
    scan,
    file: folder.file,
    variants: [...folder.variants.values()],
    files: filesOf(folder.file),
  },
});

/** How long the mock takes to read a frame at import. */
export const READ_MS = 110;
/** How long the mock takes to write one exported frame. */
export const EXPORT_MS = 120;
/** Where the mock's file dialogs export a key map to, and import it from. */
export const KEYMAP_PATH = '/Users/eva/Desktop/halid keys.json';
/** The film base the mock's analysis finds in a new import. */
const SAMPLE_BASE: [number, number, number] = [0.8, 0.45, 0.25];

/** How the mock carries out one kind of effect, and in which phase of a batch's. */
interface Carry<T extends Effect['type']> {
  phase: number;
  run(e: Extract<Effect, { type: T }>): void;
}

class MockShell implements Transport {
  private listeners = new Set<(batch: Batch) => void>();
  private seq = 0;
  private formats = new Map<string, FormatInfo>();
  /** The open scan, as the core's events say: what a sample is of. */
  private open: { scan: ScanId; variant: VariantId } | null = null;
  /** The offline scans, as the core's events say. */
  private offline = new Set<ScanId>();
  private renderer;
  /** The folder listed for import, as the core's events say: the previews draw its files. */
  private listed: FolderListing | null = null;
  /** The answers to effects the input that asked waits for: told the core after its batch. */
  private answers: Fact[] = [];

  constructor(
    private core: WasmCore,
    private disk: MockDisk,
    /** How long reading each file of a folder to import takes, in ms: 0, at once. */
    private glanceMs = 0,
  ) {
    this.renderer = mockRenderer(
      disk,
      (format) => this.formats.get(JSON.stringify(format)),
      () => this.listed,
    );
  }

  /**
   * Start the way the app does after a session in which every drive was
   * connected: the library with its cached summaries, and the scans whose
   * drives are gone marked offline.
   */
  start() {
    // The library is written once, when every scan is in.
    this.deferWrites = true;
    this.core.init({
      library: { schemaVersion: LIBRARY_SCHEMA_VERSION, rolls: this.disk.library },
      setups: this.disk.setups,
    });
    for (const r of this.disk.library) for (const s of r.scans) this.run(scanLoaded(s.id, this.disk.folder(s.path)!));
    this.deferWrites = false;
    this.writeDue();
    this.core.init({
      library: { schemaVersion: LIBRARY_SCHEMA_VERSION, rolls: this.disk.library },
      customStocks: this.disk.customStocks,
      setups: this.disk.setups,
      recipes: this.disk.recipes?.recipes,
      recipeByStock: this.disk.recipes?.byStock,
      exportPresets: this.disk.exportPresets,
      preferences: this.disk.preferences,
      keymap: this.disk.keymap,
    });
    for (const r of this.disk.library)
      for (const s of r.scans)
        if (!this.disk.isOnline(s.path)) this.run({ kind: 'fact', input: { type: 'scanUnavailable', scan: s.id } });
    const catalog = this.run({ kind: 'command', input: { type: 'getCatalog' } });
    if (catalog.outcome.status === 'ok' && catalog.outcome.value.type === 'catalog')
      for (const f of catalog.outcome.value.formats) this.formats.set(JSON.stringify(f.format), f);
  }

  /** Documents to write, as the core has them then (the app debounces; the mock writes at once). */
  private due = new Map<string, DocRef>();
  private deferWrites = false;

  private writeDue() {
    for (const ref of this.due.values()) {
      const doc = this.core.document(ref);
      if (doc) this.disk.write(doc);
    }
    this.due.clear();
  }

  onBatch(listener: (batch: Batch) => void) {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  async send(command: Request): Promise<Response> {
    switch (command.type) {
      case 'scanFolder': {
        // A folder to import, or a scan's, with the settings it has: the
        // shell lists it, and the core has its files read (`readFolder`)
        // and sums it up.
        const { path } = command;
        const files = this.disk.glances(path);
        if (!files) return this.refuse({ type: 'emptyFolder' });
        return this.run({
          kind: 'fact',
          input: {
            type: 'folderFound',
            path,
            files: files.map((f) => f.name),
            settings: this.disk.settings(path),
            beside: this.disk.beside(path),
          },
        });
      }
      case 'importScan': {
        const { path, target, setup, recipe, scanDate, settings: answer } = command;
        const sample = this.disk.sample(path);
        const folder = sample ? undefined : this.disk.read(path);
        if (!sample && !folder) return this.refuse({ type: 'emptyFolder' });
        // Every file, the setup's flat-field too: the core leaves it out.
        const files = sample ? rawFiles(sample.files.map((f) => f.name)) : filesOf(folder!.file);
        const fact = (state: FolderState): FolderImport => ({
          path,
          files,
          target,
          setup,
          recipe,
          scanDate,
          state,
          settings: answer,
          aside: null,
        });
        // A scan's folder carries its state; with Start over, the core has
        // it set aside first (FR-IMP-09).
        const settings = this.disk.settings(path);
        if (answer === 'startOver' && settings)
          return this.run({ kind: 'fact', input: { type: 'import', ...fact({ type: 'fresh' }), aside: settings } });
        const state: FolderState =
          settings?.type === 'unreadable'
            ? settings
            : settings && folder
              ? { type: 'saved', scan: { file: folder.file, variants: [...folder.variants.values()] } }
              : { type: 'fresh' };
        return this.run({ kind: 'fact', input: { type: 'import', ...fact(state) } });
      }
      case 'checkFlat': {
        const flat = flatOn(command.flat, !!command.folder);
        if (flat === 'missing') return this.refuse({ type: 'unreadable', file: command.flat, problem: 'notFound' });
        return this.reply({
          type: 'flatChecked',
          warnings: flat.warnings,
          peak: flat.peak,
          camera: command.folder ? SCAN_CAMERA : null,
        });
      }
      // The samplers read the frame's pixels in the app; the mock's
      // frames lean a touch red, and sit in a holder with a band of rebate
      // round them.
      case 'pickNeutral': {
        if (!this.open) return this.refuse({ type: 'noOpenScan' });
        const n: [number, number, number] = [0.52, 0.5, 0.48];
        return this.run({
          kind: 'fact',
          input: { type: 'neutralSampled', ...this.open, frame: command.frame, n, apply: command.apply },
        });
      }
      case 'sampleBase': {
        if (!this.open) return this.refuse({ type: 'noOpenScan' });
        const { x, y, w, h } = command.region;
        const on: Surface = surfaceAt(this.capture(this.disk.pathOf(this.open.scan)), [x + w / 2, y + h / 2]);
        const base = on === 'holder' ? null : SAMPLE_BASE;
        return this.run({
          kind: 'fact',
          input: { type: 'baseSampled', ...this.open, frame: command.frame, on, base, apply: command.apply },
        });
      }
      case 'checkScans': {
        // Which folders are there: the core decides what follows (FR-LIB-11).
        // The mock's RAW files are never renamed, so they aren't listed again.
        const folders = this.disk.library.flatMap((r) =>
          r.scans.map((s) => ({ scan: s.id, there: this.disk.exists(s.path), files: null })),
        );
        this.run({ kind: 'fact', input: { type: 'foldersChecked', folders } });
        return { seq: this.seq, outcome: { status: 'ok', value: { type: 'done' } } };
      }
      case 'exportKeyMap': {
        const doc = this.core.document({ type: 'keyMap' });
        if (doc?.type === 'keyMap') this.disk.keymapFiles.set(command.path, doc.file);
        return this.reply({ type: 'done' });
      }
      case 'readKeyMap': {
        const file = this.disk.keymapFiles.get(command.path);
        if (!file)
          return this.refuse({
            type: 'unreadableState',
            problem: { type: 'unreadable', file: command.path, problem: 'notFound' },
          });
        return this.reply({ type: 'keyMap', overrides: file.overrides });
      }
      // The sample's scans were all made with one camera.
      case 'scanCamera':
        return this.reply({ type: 'scanCamera', camera: this.open ? SCAN_CAMERA : null });
      case 'relinkScan': {
        const others = this.core
          .relinkCandidates(command.scan, command.path)
          .filter((c) => this.disk.exists(c.path))
          .map((c) => ({ scan: c.scan, folder: this.disk.found(c.path) }));
        const chosen = this.disk.found(command.path);
        return this.run({ kind: 'fact', input: { type: 'relink', scan: command.scan, chosen, others } });
      }
      // "Start over", as the shell does it: the core says whether it
      // can, the saved state goes aside, and the scan is made anew from its
      // folder's RAW files.
      // FR-DATA-08: a scan's earlier settings, and bringing them back.
      case 'earlierSettings': {
        const path = this.disk.pathOf(command.scan);
        if (!path) return this.refuse({ type: 'notFound', what: 'scan', id: command.scan });
        return this.reply({ type: 'earlierSettings', earlier: this.disk.earlierSettings(path) });
      }
      case 'bringBack': {
        const { scan, name } = command;
        const path = this.disk.pathOf(scan);
        const earlier = path ? this.disk.earlierSettings(path).find((e) => e.name === name) : undefined;
        if (!path || !earlier) return this.refuse({ type: 'notFound', what: 'earlierSettings', id: name });
        const own = this.disk.read(path);
        const check = this.core.bringingBack(scan, earlier.settings, own ? filesOf(own.file).map((f) => f.name) : []);
        if (check.status === 'error') return this.refuse(check.value);
        const setAside = this.disk.bringBack(path, name);
        const folder = this.disk.read(path);
        if (setAside === undefined || !folder)
          return this.refuse({ type: 'notFound', what: 'earlierSettings', id: name });
        const state = { file: folder.file, variants: [...folder.variants.values()] };
        return this.run({
          kind: 'fact',
          input: { type: 'broughtBack', scan, path, files: filesOf(folder.file), state, setAside },
        });
      }
      case 'startOver': {
        const path = this.disk.pathOf(command.scan);
        const folder = path ? this.disk.read(path) : undefined;
        const files = folder ? filesOf(folder.file) : [];
        return this.run({ kind: 'fact', input: { type: 'startingOver', scan: command.scan, files } });
      }
      default: {
        // A folder gone since it was last looked for is offline before the command (FR-LIB-11).
        for (const { scan, folder } of this.core.needs(command).lookFor)
          if (!this.disk.exists(folder)) this.run({ kind: 'fact', input: { type: 'scanUnavailable', scan } });
        const needs = this.core.needs(command);
        for (const { scan, folder } of needs.scans) this.load(scan, folder);
        // An export's destination: can it be written to (FR-EXP-10)?
        if (needs.writable)
          this.run({
            kind: 'fact',
            input: { type: 'destinationChecked', folder: needs.writable, writable: this.disk.writable(needs.writable) },
          });
        return this.run({ kind: 'command', input: command });
      }
    }
  }

  private load(scan: ScanId, path: string): Response {
    const damaged = this.disk.damagedFile(path);
    if (damaged)
      return this.run({
        kind: 'fact',
        input: { type: 'scanUnreadable', scan, problem: { type: 'damaged', file: damaged } },
      });
    const folder = this.disk.read(path);
    return this.run(folder ? scanLoaded(scan, folder) : { kind: 'fact', input: { type: 'scanUnavailable', scan } });
  }

  private run(input: Input): Response {
    const out = this.core.handle(input);
    this.seq = out.batch.seq;
    for (const e of out.batch.events) {
      if (e.type === 'scanOpened') this.open = { scan: e.snapshot.variant.scan, variant: e.snapshot.variant.meta.id };
      else if (e.type === 'scanClosed') this.open = null;
      else if (e.type === 'scanStatus') {
        if (e.offline) this.offline.add(e.scan);
        else this.offline.delete(e.scan);
      } else if (e.type === 'folderListed') this.listed = e.listing;
    }
    for (const listener of this.listeners) listener(out.batch);
    this.carryOut(out.effects);
    // An input that waits on the shell's answers is replied to with the core's reply to them.
    let response = out.response;
    for (const answer of this.answers.splice(0)) {
      const answered = this.run({ kind: 'fact', input: answer });
      if (response.outcome.status === 'ok' && response.outcome.value.type === 'pending') response = answered;
    }
    return response;
  }

  /**
   * What the mock does with each of the core's effects, as halid-engine's
   * `carry_out` does (a new kind doesn't compile until it's here), and
   * when: phase by phase, each phase's in the batch's order. The documents
   * come first, and are written before the rest, so renders see the
   * settings they were asked for.
   */
  private readonly effects: { [T in Effect['type']]: Carry<T> } = {
    write: { phase: 0, run: (e) => this.due.set(JSON.stringify(e.doc), e.doc) },
    deleteVariant: { phase: 0, run: (e) => this.disk.deleteVariant(e.folder, e.variant) },
    // The mock's previews are made as they're asked for: it has none to forget,
    // and finds a frame's file on its disk.
    dropPreviews: { phase: 0, run: () => {} },
    frameFiles: { phase: 0, run: () => {} },
    readScan: { phase: 1, run: (e) => this.load(e.scan, e.folder) },
    analyse: { phase: 2, run: (e) => this.analyse(e) },
    checkFlats: { phase: 3, run: (e) => this.checkFlats(e.flats) },
    checkImportFlat: { phase: 3, run: (e) => this.checkImportFlat(e) },
    // The sample disk's scan folders hold only their frames: no flat-field is found beside them.
    findFlats: { phase: 0, run: () => {} },
    readFolder: { phase: 3, run: (e) => this.readFolder(e) },
    stopReadingFolder: { phase: 3, run: () => this.stopReadingFolder() },
    setAside: {
      phase: 0,
      run: (e) => {
        this.disk.setAside(e.folder, e.name);
        this.answers.push({ type: 'setAside', folder: e.folder, problem: null });
      },
    },
    // The mock's previews draw a listed folder's files from its listing.
    showFolder: { phase: 0, run: () => {} },
    export: { phase: 4, run: (e) => this.exportJob(e.job) },
    cancelExport: { phase: 5, run: (e) => this.cancelExport(e.job) },
    render: { phase: 6, run: (e) => this.render(e) },
  };

  private carryOut(effects: Effect[]) {
    const last = Math.max(...Object.values(this.effects).map((c) => c.phase));
    for (let phase = 0; phase <= last; phase++) {
      for (const e of effects) {
        const carry = this.effects[e.type] as Carry<Effect['type']>;
        if (carry.phase === phase) carry.run(e);
      }
      if (phase === 0 && !this.deferWrites) this.writeDue();
    }
  }

  /** A variant's frames rendered, with the fake pixels of src/mock. */
  private render(e: Extract<Effect, { type: 'render' }>) {
    const bw = e.look.filmType === 'bw';
    for (const f of e.frames) {
      const stats = this.renderer.render(e.source.folder, f.index, f.edit, bw);
      if (stats)
        this.run({
          kind: 'fact',
          input: {
            type: 'rendered',
            scan: e.scan,
            variant: e.variant,
            frame: f.frame,
            rev: f.rev,
            stats,
            capture: CAPTURE,
          },
        });
    }
  }

  /** Exports being written: each job's timer, and the frame it's on. */
  private exporting = new Map<number, { timer: ReturnType<typeof setTimeout>; frame: FrameId | null }>();

  /**
   * An export job, as the runner writes it (§9.5): its frames one after
   * another, each a moment, reported as it starts and as it ends.
   */
  private exportJob(job: ExportJob) {
    const step = (i: number) => {
      const f = job.frames[i];
      if (!f) {
        this.exporting.delete(job.job);
        return;
      }
      const frame = f.render.frame;
      this.run({ kind: 'fact', input: { type: 'exportFrameStarted', job: job.job, frame } });
      const timer = setTimeout(() => {
        const outcome = this.disk.writeExport(`${job.destination}/${f.name}`, job.ifExists);
        this.exporting.set(job.job, { timer, frame: null });
        this.run({ kind: 'fact', input: { type: 'exportFrameEnded', job: job.job, frame, outcome } });
        step(i + 1);
      }, EXPORT_MS);
      this.exporting.set(job.job, { timer, frame });
    };
    step(0);
  }

  /** Stop an export: the frame being written ends cancelled (the core cancelled the rest). */
  private cancelExport(job: number) {
    const running = this.exporting.get(job);
    if (!running) return;
    clearTimeout(running.timer);
    this.exporting.delete(job);
    if (running.frame)
      this.run({
        kind: 'fact',
        input: { type: 'exportFrameEnded', job, frame: running.frame, outcome: { type: 'cancelled' } },
      });
  }

  /** The folder to import being read: the timer of its next file. */
  private reading: ReturnType<typeof setTimeout> | null = null;

  /**
   * A folder to import, read file by file as the shell reads them, how
   * many so far reported as it goes: `glanceMs` each, or all at once.
   */
  private readFolder(e: Extract<Effect, { type: 'readFolder' }>) {
    this.stopReadingFolder();
    const files = (this.disk.glances(e.path) ?? []).filter((f) => e.files.includes(f.name));
    const read = (n: number) => {
      if (n) this.run({ kind: 'fact', input: { type: 'folderProgress', rev: e.rev, read: n } });
      if (n < e.files.length) {
        if (this.glanceMs) this.reading = setTimeout(() => read(n + 1), this.glanceMs);
        else read(n + 1);
        return;
      }
      this.reading = null;
      this.run({ kind: 'fact', input: { type: 'folderRead', rev: e.rev, files } });
    };
    read(0);
  }

  /** Stop reading the folder to import: a new import let it go, or another is read. */
  private stopReadingFolder() {
    if (this.reading) clearTimeout(this.reading);
    this.reading = null;
  }

  /** The sample disk's flat-field files, as the shell checks them: there, and how they're exposed. */
  private checkFlats(paths: string[]) {
    const flats: FlatCheck[] = paths.map((flat) => {
      const f = flatOn(flat, false);
      if (f === 'missing') return { flat, state: { type: 'missing' } };
      return { flat, state: f.warnings.length ? { type: 'warned', warnings: f.warnings } : { type: 'ok' } };
    });
    this.run({ kind: 'fact', input: { type: 'flatsChecked', flats } });
  }

  /** The import's flat-field checked against its folder, as the shell checks it: its picture is the mock's own. */
  private checkImportFlat({ flat, rev }: Extract<Effect, { type: 'checkImportFlat' }>) {
    const f = flatOn(flat, true);
    const check: ImportFlatCheck =
      f === 'missing'
        ? { type: 'refused', error: { type: 'unreadable', file: flat, problem: 'notFound' } }
        : { type: 'checked', warnings: f.warnings, peak: f.peak, camera: SCAN_CAMERA };
    this.run({ kind: 'fact', input: { type: 'importFlatChecked', rev, check } });
  }

  private capture(folder: string | undefined) {
    const roll = folder ? this.disk.folder(folder)?.file.roll : undefined;
    return captureOf((format) => this.formats.get(JSON.stringify(format)), roll?.format ?? '35mm');
  }

  /** Where the mock's detection finds frame `index` (from 1) on its capture, in its pixels. */
  private detection(folder: string, index: number): Corners | null {
    const f = this.disk.folder(folder);
    if (!f) return null;
    const unsure = UNSURE[f.pixels.pixels]?.includes(index) ?? false;
    const points = mockCorners(this.capture(folder), unsure).map(([x, y]) => [x * CAPTURE[0], y * CAPTURE[1]]);
    return { points: points as Corners['points'], origin: unsure ? 'unsure' : 'detected' };
  }

  /**
   * A variant's analysis. A new import's frames are read one by one, then
   * found on their captures at once, as the engine reports them after the
   * roll's second look, then its film base is found. The seed's frames are
   * read and found at once, as the engine finds them in its cache; their
   * own base and levels stay.
   */
  private analyse(e: Extract<Effect, { type: 'analyse' }>) {
    const read = (f: (typeof e.frames)[number]) =>
      this.run({ kind: 'fact', input: { type: 'frameRead', scan: e.scan, frame: f.frame, problem: null } });
    const detected = (f: (typeof e.frames)[number]) =>
      this.run({
        kind: 'fact',
        input: {
          type: 'frameDetected',
          scan: e.scan,
          variant: e.variant,
          rev: e.rev,
          frame: f.frame,
          corners: this.detection(e.source.folder, Number(f.frame.slice(1))),
          edges: mockEdges(this.capture(e.source.folder), CAPTURE),
        },
      });
    if (e.look.base.rgb)
      return e.frames.forEach((f) => {
        read(f);
        detected(f);
      });
    e.frames.forEach((f, i) => setTimeout(() => read(f), READ_MS * (i + 1)));
    setTimeout(
      () => {
        e.frames.forEach(detected);
        this.run({
          kind: 'fact',
          // The sample has no blank frames to skip (FR-LAB-19).
          input: {
            type: 'analysed',
            scan: e.scan,
            variant: e.variant,
            rev: e.rev,
            base: SAMPLE_BASE,
            exposure: {},
            roll: null,
            blanks: [],
          },
        });
      },
      READ_MS * (e.frames.length + 1),
    );
  }

  /**
   * A reply from the shell itself, with no change to the state: it is
   * caught up with the latest batch. (The UI's first command is `snapshot`,
   * so it has seen every batch number before its first shell command.)
   */
  private reply(value: Reply): Response {
    return { seq: this.seq, outcome: { status: 'ok', value } };
  }

  private refuse(value: CommandError): Response {
    return { seq: this.seq, outcome: { status: 'error', value } };
  }

  get previews() {
    return this.renderer.previews;
  }
}

/**
 * Where "Locate…" finds a scan last seen at `lastSeen`, in the mock: a
 * folder that holds another scan; its drive, renamed; a copy of its RAW
 * files without its saved state; and its drive, reconnected.
 */
function locations(disk: MockDisk, lastSeen: string): { path: string; go?: () => void }[] {
  const renamed = lastSeen.replace(/^\/Volumes\/[^/]+/, RENAMED_DRIVE);
  const copy = `/Volumes/USB-COPY/${baseName(lastSeen)}`;
  return [
    { path: '/Users/eva/Scans/2026-07 hp5 a' },
    { path: renamed, go: () => disk.renameDrive(lastSeen, RENAMED_DRIVE) },
    { path: copy, go: () => disk.copyRawFiles(lastSeen, copy) },
    { path: lastSeen, go: () => disk.connect(lastSeen) },
  ];
}
const RENAMED_DRIVE = '/Volumes/ARCHIVE-2026';

interface MockOptions {
  /** The sample library, then older rolls up to this many (NFR-PERF-08). */
  rolls?: number;
  /** A first start (FR-HELP-01), no rolls; the folders to import stay. */
  fresh?: boolean;
  /** The first roll's scan has damaged settings with no good copy. */
  damaged?: boolean;
  /**
   * The version an update check finds (NFR-DIST-02), with `notes`;
   * without one, the mock is a build with no update key.
   */
  update?: string;
  notes?: string;
  /** The app's version: 'mock' unless given. */
  version?: string;
  /** The changelog the app is bundled with: a sample unless given; null for a build without one. */
  changelog?: string | null;
  /**
   * The version that ran before, so this start is an update's first (the
   * sample's newest release, unless `version` says).
   */
  updatedFrom?: string;
  /**
   * How long reading each file of a folder to import takes, in ms, as it
   * does in the app (0.15 s or more for a roll): at once unless given.
   */
  glanceMs?: number;
}

/** What the browser build's URL asks for: `?rolls=500`, `?fresh`, `?damaged`, `?update=0.2.0`, `?updatedFrom=0.1.0`, `?glanceMs=40`. */
function urlOptions(): MockOptions {
  if (typeof location === 'undefined') return {};
  const q = new URLSearchParams(location.search);
  return {
    rolls: Number(q.get('rolls')) || undefined,
    fresh: q.has('fresh'),
    damaged: q.has('damaged'),
    update: q.get('update') || undefined,
    updatedFrom: q.get('updatedFrom') || undefined,
    glanceMs: Number(q.get('glanceMs')) || undefined,
  };
}

/** A mock backend on a fresh copy of the sample disk: as the URL asks, unless `given` says. */
export async function createMockBackend(given: MockOptions = {}): Promise<Backend> {
  const options = { ...urlOptions(), ...given };
  const { fresh, update, updatedFrom } = options;
  const library = seed(options.rolls);
  const version = options.version ?? (updatedFrom ? SAMPLE_NEWEST : 'mock');
  const disk = new MockDisk(fresh ? { ...library, rolls: [], folders: [], offline: [] } : library);
  // The rest are the core's defaults.
  if (updatedFrom) disk.preferences = { lastVersion: updatedFrom } as Preferences;
  inUse = disk;
  const shell = new MockShell(await loadCore(), disk, options.glanceMs);
  shell.start();
  const first = disk.library[0]?.scans[0];
  if (options.damaged && first) disk.damage(first.path);
  const sample = disk.sample('/Users/eva/Scans/2026-09-22 ektar');
  // An import's folders, as if the user went there: the sample folders in
  // turn, then CineStill's, which has its settings (FR-IMP-09).
  const imported = '/Users/eva/Scans/2026-09 cinestill';
  const folders = [...disk.samplePaths(), ...(disk.exists(imported) ? [imported] : [])];
  let chosen = 0;
  let picks = 0;
  let located = 0;
  return createBackend(shell, shell.previews, {
    async chooseFolder(picker) {
      if (!picker?.locate) return folders[chosen++ % folders.length] ?? null;
      // "Locate…": places in turn, as if the user went there.
      const place = locations(disk, picker.near)[located++ % 4];
      place.go?.();
      return place.path;
    },
    // The sample flats in turn: one with problems, then a good one.
    chooseRaw: async () => PICKED_FLATS[picks++ % PICKED_FLATS.length],
    onDropFolder(listener) {
      if (typeof window === 'undefined') return () => {};
      const over = (e: DragEvent) => e.preventDefault();
      // A browser doesn't say where a dropped folder is: in the mock it's the sample.
      const drop = (e: DragEvent) => {
        e.preventDefault();
        if (sample) listener(sample.path);
      };
      window.addEventListener('dragover', over);
      window.addEventListener('drop', drop);
      return () => {
        window.removeEventListener('dragover', over);
        window.removeEventListener('drop', drop);
      };
    },
    onFocus(listener) {
      if (typeof window === 'undefined') return () => {};
      window.addEventListener('focus', listener);
      return () => window.removeEventListener('focus', listener);
    },
    chooseExportFolder: async () => '/Users/eva/Pictures/film',
    chooseKeyMapToSave: async () => KEYMAP_PATH,
    chooseKeyMap: async () => KEYMAP_PATH,
    async openUrl(url) {
      recorded.opened.push(url);
    },
    thirdPartyNotices: async () => NOTICES,
    changelog: async () => (options.changelog === undefined ? CHANGELOG : options.changelog),
    onMenu: () => () => {},
    // A browser's zoom is the user's: the tests set the page's size instead.
    async setScale(factor) {
      recorded.scales.push(factor);
    },
    async reveal(path) {
      recorded.revealed.push(path);
    },
    async quit() {
      recorded.quits.push(Date.now());
    },
    onQuitRequested(listener) {
      quitListeners.add(listener);
      return () => quitListeners.delete(listener);
    },
    log(message) {
      recorded.logged.push(message);
    },
    appInfo: async () => ({ version, os: 'browser', logPath: null }),
    async checkUpdate(force) {
      recorded.updateChecks.push(force);
      return update
        ? { type: 'available', version: update, notes: options.notes ?? updateNotes(update), date: null }
        : { type: 'notSetUp' };
    },
    async installUpdate() {
      recorded.installs.push(Date.now());
    },
  });
}

/** What the app asked of the mock's platform, in order: for the tests. */
export const recorded = {
  /** What it showed in the file manager. */
  revealed: [] as string[],
  /** The pages it opened in the browser. */
  opened: [] as string[],
  /** The UI scales it asked for. */
  scales: [] as number[],
  /** When it quit. */
  quits: [] as number[],
  logged: [] as string[],
  /** The update checks (`force` each), and the installs. */
  updateChecks: [] as boolean[],
  installs: [] as number[],
};
/** An update's notes as the manifest carries them: a changelog's latest releases. */
const updateNotes = (version: string) => `## ${version}\n\n### Features\n\n- What's new in ${version}.\n`;
/** The sample changelog's newest release. */
const SAMPLE_NEWEST = '0.2.0';
/** The mock's changelog: what a release build carries, as Knope writes it. */
const CHANGELOG = `# Changelog

What changes in each release of Halid, newest first.

## 0.2.0 (2026-11-02)

### Features

- Help's *What's new* lists every release's changes, and an update shows what's new in it, once.
- Recipes carry over to the next roll of the same stock.

### Fixes

- The command palette opens on an empty library too.
- \`F1\` leads every page's key hints, so Help is found.

## 0.1.0 (2026-10-28)

### Features

#### Halid's first public beta

Everything below is new: this is Halid's first release.

**Converting**

- Camera scans of C-41 and B&W negatives, from CR2, CR3, NEF, ARW, RAF, ORF, RW2, PEF and DNG files
  ([supported cameras](docs/cameras.md)).
- The film base sampled from the rebate, and roll-wide auto levels, so a roll converts consistently.

**Lab mode**

- Density, cyan, magenta, yellow, contrast and saturation in fixed steps, with the lab sign convention.
- Accept, skip, or give a frame's steps to the rest of the roll; per-frame undo.
`;
/** The mock's notices: what a release build carries, shortened. */
const NOTICES =
  '# Third-party notices\n\n## serde 1.0 · MIT OR Apache-2.0\n\nCopyright (c) David Tolnay and the serde developers.\n';
const quitListeners = new Set<() => void>();
/** The disk of the mock backend last made: the one the tests' session uses. */
let inUse: MockDisk | undefined;
/** As if the user plugged the drive holding `path` back in. */
export function plugIn(path: string) {
  inUse?.connect(path);
}
/** As if the user quit the app (Cmd Q, or the window closed) while it exports. */
export function requestQuit() {
  for (const l of quitListeners) l();
}
