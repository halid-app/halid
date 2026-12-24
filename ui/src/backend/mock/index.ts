// The real core (halid-state as WebAssembly) and a stand-in shell (§9.3): all at once, but an import's reads.
import type {
  Batch,
  Command,
  Corners,
  DocRef,
  Effect,
  ExistingScan,
  ExportJob,
  Fact,
  FlatCheck,
  FlatReport,
  FlatWarning,
  FolderImport,
  FolderListing,
  FolderState,
  FormatInfo,
  FrameId,
  Input,
  Preferences,
  Recipe,
  Response,
  ScanId,
  Surface,
} from '../contract.gen';
import { LIBRARY_SCHEMA_VERSION } from '../contract.gen';
import { createBackend, type Backend, type Transport } from '../client';
import { baseName } from '../../lib/paths';
import { CAPTURE, mockCorners, mockEdges, surfaceAt } from '../../mock/capture';
import { FLAT_FILES, PICKED_FLATS, SCAN_CAMERA, seed, SHARE, UNSURE, type MockFlat } from '../../mock/seed';
import { filesOf, MockDisk, rawFiles } from './disk';
import { captureOf, mockRenderer } from './previews';
import { loadCore, type WasmCore } from './wasm';

const GOOD_FLAT: MockFlat = { peak: 0.72, warnings: [] };

const exposure = (w: FlatWarning) => w.type === 'clipped' || w.type === 'underexposed';

function flatOn(path: string, againstScans: boolean): MockFlat | 'missing' {
  const flat = FLAT_FILES[path] ?? GOOD_FLAT;
  if (flat === 'missing' || againstScans) return flat;
  return { ...flat, warnings: flat.warnings.filter(exposure) };
}

const scanLoaded = (scan: ScanId, existing: ExistingScan): Fact => ({
  type: 'scanLoaded',
  scan,
  ...existing,
  files: filesOf(existing.file),
  keptAt: null,
});

/** How long the mock takes to read a frame at import. */
export const READ_MS = 110;
/** How long the mock takes to write one exported frame. */
export const EXPORT_MS = 120;
export const KEYMAP_PATH = '/Users/eva/Desktop/halid keys.json';
const SAMPLE_BASE: [number, number, number] = [0.8, 0.45, 0.25];

interface Carry<T extends Effect['type']> {
  phase: number;
  run(e: Extract<Effect, { type: T }>): void;
}

class MockShell implements Transport {
  private listeners = new Set<(batch: Batch) => void>();
  private formats = new Map<string, FormatInfo>();
  private offline = new Set<ScanId>();
  private renderer;
  private listed: FolderListing | null = null;
  /** Told the core after the batch of the input that asked. */
  private answers: Fact[] = [];
  /** What the app answers off its thread: told once the input has its reply. */
  private aside: Fact[] = [];

  constructor(
    private core: WasmCore,
    private disk: MockDisk,
    private glanceMs = 0,
  ) {
    this.renderer = mockRenderer(
      disk,
      (format) => this.formats.get(JSON.stringify(format)),
      () => this.listed,
    );
  }

  /** As the app starts after a session in which every drive was connected. */
  start() {
    // The library is written once, when every scan is in.
    this.deferWrites = true;
    this.core.init({
      library: { schemaVersion: LIBRARY_SCHEMA_VERSION, rolls: this.disk.library },
      setups: this.disk.setups,
    });
    for (const r of this.disk.library)
      for (const s of r.scans)
        this.run({ kind: 'fact', input: scanLoaded(s.id, this.disk.existing(this.disk.folder(s.path)!)) });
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
    const gone = this.disk.library
      .flatMap((r) => r.scans)
      .filter((s) => !this.disk.isOnline(s.path))
      .map((s) => ({ scan: s.id, gone: this.disk.goneFrom(s.path) }));
    if (gone.length) this.run({ kind: 'fact', input: { type: 'lookedFor', gone } });
    const catalog = this.run({ kind: 'command', input: { type: 'getCatalog' } });
    if (catalog.outcome.status === 'ok' && catalog.outcome.value.type === 'catalog')
      for (const f of catalog.outcome.value.formats) this.formats.set(JSON.stringify(f.format), f);
  }

  /** The app debounces these; the mock writes them at once. */
  private due = new Map<string, DocRef>();
  private deferWrites = false;

  private writeDue() {
    const due = [...this.due.values()];
    this.due.clear();
    for (const doc of due) {
      const content = this.core.document(doc);
      const wrote = content && this.disk.write(content);
      if (!wrote) continue;
      this.run({
        kind: 'fact',
        input:
          'changed' in wrote
            ? { type: 'changedElsewhere', doc, stamp: wrote.changed }
            : { type: 'saved', doc, stamp: wrote.stamp, keptAt: null },
      });
    }
  }

  onBatch(listener: (batch: Batch) => void) {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  async send(command: Command): Promise<Response> {
    return this.run({ kind: 'command', input: command });
  }

  private readScan(scan: ScanId, path: string): Fact {
    const damaged = this.disk.damagedFile(path);
    if (damaged) return { type: 'scanUnreadable', scan, problem: { type: 'damaged', file: damaged } };
    const folder = this.disk.read(path);
    return folder
      ? scanLoaded(scan, this.disk.existing(folder))
      : { type: 'scanUnavailable', scan, gone: this.disk.exists(path) ? null : this.disk.goneFrom(path) };
  }

  private run(input: Input): Response {
    const out = this.core.handle(input);
    for (const e of out.batch.events) {
      if (e.type === 'scanStatus') {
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
    for (const fact of this.aside.splice(0)) this.run({ kind: 'fact', input: fact });
    return response;
  }

  /** As halid-engine's `carry_out`, phase by phase: documents first, so renders see the settings they asked for. */
  private readonly effects: { [T in Effect['type']]: Carry<T> } = {
    write: { phase: 0, run: (e) => this.due.set(JSON.stringify(e.doc), e.doc) },
    deleteVariant: { phase: 0, run: (e) => this.disk.deleteVariant(e.folder, e.variant) },
    // The mock's previews are made as they're asked for, from its disk: none to forget.
    dropPreviews: { phase: 0, run: () => {} },
    frameFiles: { phase: 0, run: () => {} },
    readScan: { phase: 1, run: (e) => this.answers.push(this.readScan(e.scan, e.folder)) },
    // FR-LIB-11: a folder gone is offline.
    lookFor: {
      phase: 0,
      run: ({ folders }) =>
        this.answers.push({
          type: 'lookedFor',
          gone: folders
            .filter((f) => !this.disk.exists(f.folder))
            .map((f) => ({ scan: f.scan, gone: this.disk.goneFrom(f.folder) })),
        }),
    },
    lookAfter: {
      phase: 0,
      run: ({ scan, folder }) =>
        this.aside.push({
          type: 'lookedAfter',
          scan,
          folder,
          gone: this.disk.exists(folder) ? null : this.disk.goneFrom(folder),
        }),
    },
    checkDestination: {
      phase: 0,
      run: ({ folder, names }) =>
        this.answers.push({
          type: 'destinationChecked',
          folder,
          writable: this.disk.writable(folder),
          existing: names.filter((n) => this.disk.isExported(`${folder}/${n}`)),
        }),
    },
    checkWritable: {
      phase: 0,
      run: ({ folder }) =>
        this.aside.push({ type: 'destinationChecked', folder, writable: this.disk.writable(folder), existing: [] }),
    },
    // What's due is written after each batch's documents, below: all of it, before the answer's told.
    saveAll: { phase: 0, run: () => this.answers.push({ type: 'savedAll' }) },
    // The mock's thumbnails are drawn as they're asked for: it keeps none.
    keepThumbs: { phase: 0, run: () => {} },
    analyse: { phase: 2, run: (e) => this.analyse(e) },
    checkFlats: { phase: 3, run: (e) => this.checkFlats(e.flats) },
    checkImportFlat: { phase: 3, run: (e) => this.checkImportFlat(e) },
    // The sample disk's scan folders hold only their frames: no flat-field is found beside them.
    findFlats: { phase: 0, run: () => {} },
    readFolder: { phase: 3, run: (e) => this.readFolder(e) },
    stopReadingFolder: { phase: 3, run: () => this.stopReadingFolder() },
    checkFlat: {
      phase: 0,
      run: ({ flat, folder }) => {
        const f = flatOn(flat, !!folder);
        const check: FlatReport =
          f === 'missing'
            ? { type: 'refused', error: { type: 'unreadable', file: flat, problem: 'notFound' } }
            : { type: 'checked', warnings: f.warnings, peak: f.peak, camera: folder ? SCAN_CAMERA : null };
        this.answers.push({ type: 'flatChecked', check });
      },
    },
    writeKeyMap: {
      phase: 0,
      run: ({ path, overrides }) => {
        this.disk.keymapFiles.set(path, overrides);
        this.answers.push({ type: 'keyMapWritten', path, problem: null });
      },
    },
    readKeyMap: {
      phase: 0,
      run: ({ path }) => {
        const overrides = this.disk.keymapFiles.get(path);
        this.answers.push(
          overrides
            ? { type: 'keyMapRead', overrides, problem: null }
            : { type: 'keyMapRead', overrides: [], problem: { type: 'unreadable', file: path, problem: 'notFound' } },
        );
      },
    },
    // The app samples the pixels; the mock's frames lean a touch red, in a holder with rebate round them.
    sampleNeutral: {
      phase: 0,
      run: ({ job, apply }) => {
        const n: [number, number, number] = [0.52, 0.5, 0.48];
        const { scan, variant, frame } = job;
        this.answers.push({ type: 'neutralSampled', scan, variant, frame: frame.frame, n, apply });
      },
    },
    sampleBase: {
      phase: 0,
      run: ({ job, region: { x, y, w, h }, apply }) => {
        const { scan, variant, frame } = job;
        const on: Surface = surfaceAt(this.capture(this.disk.pathOf(scan)), [x + w / 2, y + h / 2]);
        const base = on === 'holder' ? null : SAMPLE_BASE;
        this.answers.push({ type: 'baseSampled', scan, variant, frame: frame.frame, on, base, apply });
      },
    },
    readRelink: {
      phase: 0,
      run: ({ scan, chosen, others }) =>
        this.answers.push({
          type: 'relink',
          scan,
          chosen: this.disk.found(chosen),
          others: others
            .filter((o) => this.disk.exists(o.folder))
            .map((o) => ({ scan: o.scan, folder: this.disk.found(o.folder) })),
        }),
    },
    // The mock's RAW files are never renamed, so they aren't listed again.
    // The mock writes at once: nothing waits to be saved.
    checkSaved: {
      phase: 1,
      run: ({ scan, folder, rev }) =>
        this.aside.push({ type: 'savedChecked', scan, rev, stamps: this.disk.stamps(folder) }),
    },
    checkFolders: {
      phase: 0,
      run: ({ folders }) =>
        this.answers.push({
          type: 'foldersChecked',
          folders: folders.map(({ scan, folder, frames }) => {
            const there = this.disk.exists(folder);
            const holds = frames && there ? (this.disk.read(folder)?.file.scan.id ?? null) : null;
            return { scan, folder, gone: there ? null : this.disk.goneFrom(folder), holds, files: null };
          }),
        }),
    },
    // The mock's walk ends at once: what it found is told after the input, as the engine's would be.
    findScans: {
      phase: 0,
      run: ({ root, rev }) => {
        const { looked, found } = this.disk.findScans(root);
        this.aside.push(
          { type: 'findProgress', rev, looked, found: found.length },
          { type: 'scansFound', rev, looked, found },
        );
      },
    },
    stopFindingScans: { phase: 0, run: () => {} },
    readFound: {
      phase: 0,
      run: ({ rev, folders }) =>
        this.aside.push({ type: 'foundRead', rev, folders: folders.map((p) => this.disk.readFound(p)), restored: [] }),
    },
    // The mock writes at once: nothing waits to be saved again.
    saveAgain: { phase: 0, run: () => {} },
    // With Start over, its settings go to the core to set aside first (FR-IMP-09).
    readImport: {
      phase: 0,
      run: ({ path, target, setup, recipe, scanDate, settings: answer, upsideDown }) => {
        const sample = this.disk.sample(path);
        const folder = sample ? undefined : this.disk.read(path);
        // Every file, the setup's flat-field too: the core leaves it out.
        const files = sample ? rawFiles(sample.files.map((f) => f.name)) : folder ? filesOf(folder.file) : [];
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
          upsideDown,
        });
        const settings = this.disk.settings(path);
        if (answer === 'startOver' && settings) {
          this.answers.push({ type: 'import', ...fact({ type: 'fresh' }), aside: settings });
          return;
        }
        const state: FolderState =
          settings?.type === 'unreadable'
            ? settings
            : settings && folder
              ? { type: 'saved', scan: this.disk.existing(folder) }
              : { type: 'fresh' };
        this.answers.push({ type: 'import', ...fact(state) });
      },
    },
    listFolder: {
      phase: 0,
      run: ({ path }) => {
        const files = this.disk.glances(path) ?? [];
        this.answers.push({
          type: 'folderFound',
          path,
          files: files.map((f) => f.name),
          settings: this.disk.settings(path),
          beside: this.disk.beside(path),
        });
      },
    },
    startOver: {
      phase: 0,
      run: ({ scan, folder }) => {
        const read = this.disk.read(folder);
        this.answers.push({ type: 'startingOver', scan, files: read ? filesOf(read.file) : [] });
      },
    },
    readCamera: { phase: 0, run: () => this.answers.push({ type: 'cameraRead', camera: SCAN_CAMERA }) },
    readEarlier: {
      phase: 0,
      run: ({ folder }) => this.answers.push({ type: 'earlierRead', earlier: this.disk.earlierSettings(folder) }),
    },
    setAside: {
      phase: 0,
      run: (e) => {
        this.disk.setAside(e.folder, e.name);
        this.answers.push({ type: 'setAside', folder: e.folder, problem: null });
      },
    },
    peekEarlier: {
      phase: 0,
      run: ({ scan, folder, name }) => {
        const earlier = this.disk.earlierSettings(folder).find((e) => e.name === name);
        const own = this.disk.read(folder);
        this.answers.push({
          type: 'earlierPeeked',
          scan,
          name,
          settings: earlier?.settings ?? null,
          files: own ? filesOf(own.file).map((f) => f.name) : [],
        });
      },
    },
    bringBack: {
      phase: 0,
      run: ({ scan, folder: path, name }) => {
        const setAside = this.disk.bringBack(path, name);
        const folder = this.disk.read(path);
        if (setAside === undefined || !folder) {
          this.answers.push({ type: 'notBroughtBack', folder: path, problem: 'notFound' });
          return;
        }
        this.answers.push({
          type: 'broughtBack',
          scan,
          name,
          path,
          files: filesOf(folder.file),
          state: { type: 'saved', scan: this.disk.existing(folder) },
          setAside,
          keptAt: null,
          restored: [],
        });
      },
    },
    swapBack: {
      phase: 0,
      run: ({ folder, own, name }) => {
        if (own !== null) this.disk.bringBack(folder, own);
        else this.disk.setAside(folder, name);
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

  /** Each running job's frames not ended yet, the one being written first. */
  private exporting = new Map<number, { timer: ReturnType<typeof setTimeout>; frames: FrameId[] }>();

  private exportJob(job: ExportJob) {
    const left = (i: number) => job.frames.slice(i).map((f) => f.render.frame);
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
        this.exporting.set(job.job, { timer, frames: left(i + 1) });
        this.run({ kind: 'fact', input: { type: 'exportFrameEnded', job: job.job, frame, outcome } });
        step(i + 1);
      }, EXPORT_MS);
      this.exporting.set(job.job, { timer, frames: left(i) });
    };
    step(0);
  }

  /** As the engine: the frame being written ends cancelled, and so does each one never started. */
  private cancelExport(job: number) {
    const running = this.exporting.get(job);
    if (!running) return;
    clearTimeout(running.timer);
    this.exporting.delete(job);
    for (const frame of running.frames)
      this.run({ kind: 'fact', input: { type: 'exportFrameEnded', job, frame, outcome: { type: 'cancelled' } } });
  }

  private reading: ReturnType<typeof setTimeout> | null = null;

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

  private stopReadingFolder() {
    if (this.reading) clearTimeout(this.reading);
    this.reading = null;
  }

  private checkFlats(paths: string[]) {
    const flats: FlatCheck[] = paths.map((flat) => {
      const f = flatOn(flat, false);
      if (f === 'missing') return { flat, state: { type: 'missing' } };
      return { flat, state: f.warnings.length ? { type: 'warned', warnings: f.warnings } : { type: 'ok' } };
    });
    this.run({ kind: 'fact', input: { type: 'flatsChecked', flats } });
  }

  private checkImportFlat({ flat, rev }: Extract<Effect, { type: 'checkImportFlat' }>) {
    const f = flatOn(flat, true);
    const check: FlatReport =
      f === 'missing'
        ? { type: 'refused', error: { type: 'unreadable', file: flat, problem: 'notFound' } }
        : { type: 'checked', warnings: f.warnings, peak: f.peak, camera: SCAN_CAMERA };
    this.run({ kind: 'fact', input: { type: 'importFlatChecked', rev, check } });
  }

  private capture(folder: string | undefined) {
    const roll = folder ? this.disk.folder(folder)?.file.roll : undefined;
    return captureOf((format) => this.formats.get(JSON.stringify(format)), roll?.format ?? '35mm');
  }

  /** `index` counts from 1; the corners are in the capture's pixels. */
  private detection(folder: string, index: number): Corners | null {
    const f = this.disk.folder(folder);
    if (!f) return null;
    const unsure = UNSURE[f.pixels.pixels]?.includes(index) ?? false;
    const points = mockCorners(this.capture(folder), unsure).map(([x, y]) => [x * CAPTURE[0], y * CAPTURE[1]]);
    return { points: points as Corners['points'], origin: unsure ? 'unsure' : 'detected' };
  }

  /** As the engine: a new import read frame by frame, then found after the roll's second look; the seed's at once, as cached. */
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
          baseClips: false,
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
            neutralAxis: null,
            stockAxis: null,
            blanks: [],
          },
        });
      },
      READ_MS * (e.frames.length + 1),
    );
  }

  get previews() {
    return this.renderer.previews;
  }
}

/** "Locate…" in turn: another scan's folder, its drive renamed, a copy without its state, its drive back. */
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
  /** A first start (FR-HELP-01), no rolls and no scan setups; the folders to import stay. */
  fresh?: boolean;
  /** The first roll's scan has damaged settings with no good copy. */
  damaged?: boolean;
  /** What an update check finds (NFR-DIST-02); without one, the mock is a build with no update key. */
  update?: string;
  notes?: string;
  version?: string;
  /** A sample unless given; null for a build without one. */
  changelog?: string | null;
  /** The version that ran before, so this start is an update's first. */
  updatedFrom?: string;
  /** Per file of a folder to import, in ms (the app takes 0.15 s or more for a roll); at once unless given. */
  glanceMs?: number;
  /** The recipe library at start, used with no stock yet. */
  recipes?: Recipe[];
}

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

export async function createMockBackend(given: MockOptions = {}): Promise<Backend> {
  const options = { ...urlOptions(), ...given };
  const { fresh, update, updatedFrom } = options;
  const library = seed(options.rolls);
  const version = options.version ?? (updatedFrom ? SAMPLE_NEWEST : 'mock');
  const disk = new MockDisk(fresh ? { ...library, rolls: [], folders: [], offline: [] } : library);
  if (fresh) disk.setups = [];
  // The rest are the core's defaults.
  if (updatedFrom) disk.preferences = { lastVersion: updatedFrom } as Preferences;
  if (options.recipes) disk.recipes = { recipes: options.recipes, byStock: {} };
  inUse = disk;
  const shell = new MockShell(await loadCore(), disk, options.glanceMs);
  shell.start();
  const first = disk.library[0]?.scans[0];
  if (options.damaged && first) disk.damage(first.path);
  const sample = disk.sample('/Users/eva/Scans/2026-09-22 ektar');
  // The sample folders in turn, then CineStill's, which has its settings (FR-IMP-09).
  const imported = '/Users/eva/Scans/2026-09 cinestill';
  const folders = [...disk.samplePaths(), ...(disk.exists(imported) ? [imported] : [])];
  let chosen = 0;
  let picks = 0;
  let located = 0;
  return createBackend(shell, shell.previews, {
    async chooseFolder(picker) {
      if (picker?.find) return SHARE;
      if (!picker?.locate || !picker.near) return folders[chosen++ % folders.length] ?? null;
      const place = locations(disk, picker.near)[located++ % 4];
      place.go?.();
      return place.path;
    },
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
    async downloadUpdate() {
      recorded.downloads.push(Date.now());
    },
    async installUpdate() {
      recorded.installs.push(Date.now());
    },
  });
}

/** What the app asked of the mock's platform, in order: for the tests. */
export const recorded = {
  revealed: [] as string[],
  opened: [] as string[],
  scales: [] as number[],
  quits: [] as number[],
  logged: [] as string[],
  updateChecks: [] as boolean[],
  downloads: [] as number[],
  installs: [] as number[],
};
const updateNotes = (version: string) => `## ${version}\n\n### Features\n\n- What's new in ${version}.\n`;
const SAMPLE_NEWEST = '0.2.0';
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
const NOTICES =
  '# Third-party notices\n\n## serde 1.0 · MIT OR Apache-2.0\n\nCopyright (c) David Tolnay and the serde developers.\n';
const quitListeners = new Set<() => void>();
/** The disk of the mock backend last made: the tests' session's. */
let inUse: MockDisk | undefined;
export function plugIn(path: string) {
  inUse?.connect(path);
}
/** A folder moved away, its drive still there. */
export function moveAway(path: string) {
  inUse?.moveAway(path);
}
/** As another computer saves a change to a scan's folder (FR-DATA-09). */
export function changeElsewhere(path: string) {
  inUse?.changeElsewhere(path);
}
export function requestQuit() {
  for (const l of quitListeners) l();
}
