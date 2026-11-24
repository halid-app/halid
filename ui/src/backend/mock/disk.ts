// The mock's file system: the documents the app would keep on disk (SPEC
// §9.6), changed only by the core's effects, and drives that can be
// disconnected. It starts from the sample library in src/mock/seed.ts.
import type {
  Doc,
  EarlierSettings,
  ExportFailure,
  ExportPreset,
  FolderSettings,
  FoundFolder,
  FrameOutcome,
  IfExists,
  KeyMapFile,
  KeyOverride,
  Neighbour,
  Preferences,
  RawFile,
  RawGlance,
  RecipesFile,
  RollEntry,
  ScanBrief,
  ScanFile,
  ScanId,
  ScanSetup,
  Stock,
  Variant,
} from '../contract.gen';
import { findScan } from '../../domain/rolls';
import { parentOf } from '../../lib/paths';
import type { PixelKeys } from '../../mock/preview';
import { SETUPS, type SampleFolder, type Seed } from '../../mock/seed';

/** A scan folder: `scan.json`, its variants, and what its RAW files look like to the mock. */
export interface ScanFolder {
  file: ScanFile;
  variants: Map<string, Variant>;
  pixels: PixelKeys;
}

/**
 * The mock's RAW files as the shell reports them (FR-DATA-07). Its sample
 * files are never renamed, so they need no identity of their own.
 */
/** When the mock's scan folders' settings were last saved, in seconds since 1970: 24 Sep 2026, 19:40 UTC. */
const SAVED_AT = 1790278800;

/** A scan as its saved settings describe it. */
const brief = (f: ScanFile): ScanBrief => ({
  roll: f.roll.name,
  scan: f.scan.id,
  files: f.scan.frames.length,
  scanned: f.scan.scanDate ?? null,
});

export const rawFiles = (names: string[]): RawFile[] =>
  names.map((name) => ({ name, identity: { size: 0, captured: null } }));

/** A scan folder's RAW files, every frame's there. */
export const filesOf = (file: ScanFile): RawFile[] => rawFiles(file.scan.frames.map((f) => f.file));

export class MockDisk {
  library: RollEntry[];
  customStocks: Stock[] = [];
  setups: ScanSetup[] = SETUPS;
  /** The recipes (FR-ADJ-06): none to start with. */
  recipes: RecipesFile | undefined;
  /** The export presets (FR-EXP-08): none to start with. */
  exportPresets: ExportPreset[] = [];
  /** None saved yet: the core's defaults. */
  preferences: Preferences | undefined;
  /** The user's key map changes (FR-KEY-06). */
  keymap: KeyOverride[] = [];
  /** Key maps exported, by path: what an import reads back. */
  keymapFiles = new Map<string, KeyMapFile>();
  private folders = new Map<string, ScanFolder>();
  /** Folders of RAW files that haven't been imported. */
  private samples = new Map<string, SampleFolder>();
  /** Copies of scans' RAW files without their saved state. */
  private rawOnly = new Map<string, string[]>();
  private disconnected: Set<string>;
  /** Scan folders whose saved state is damaged, with no good copy. */
  private damaged = new Set<string>();
  /**
   * Settings set aside by start over (FR-DATA-08), by folder, then by name
   * beside its own: "previous", "previous-2", "damaged"… The newest last.
   */
  private earlier = new Map<string, Map<string, Pick<ScanFolder, 'file' | 'variants'> | 'damaged'>>();
  private readOnly: string[];
  private exported: Set<string>;
  private failing: Record<string, ExportFailure>;

  constructor(seed: Seed) {
    this.library = seed.rolls;
    for (const f of seed.folders)
      this.folders.set(f.path, {
        file: f.file,
        variants: new Map(f.variants.map((v) => [v.variant.id, v])),
        pixels: f.pixels,
      });
    for (const s of seed.samples) this.samples.set(s.path, s);
    this.disconnected = new Set(seed.offline);
    this.readOnly = seed.readOnly;
    this.exported = new Set(seed.exported);
    this.failing = seed.failing;
  }

  /**
   * Export a file to `path` as the shell would (§9.5): a file already there
   * is kept (the new one under the next free `_N`), left, or replaced.
   */
  writeExport(path: string, ifExists: IfExists): FrameOutcome {
    const reason = this.failing[path];
    if (reason) return { type: 'failed', reason };
    if (!this.exported.has(path)) {
      this.exported.add(path);
      return { type: 'written', path, renamed: false };
    }
    if (ifExists === 'skip') return { type: 'skipped', path };
    if (ifExists === 'replace') return { type: 'replaced', path };
    const dot = path.lastIndexOf('.');
    for (let n = 2; ; n++) {
      const next = `${path.slice(0, dot)}_${n}${path.slice(dot)}`;
      if (!this.exported.has(next)) {
        this.exported.add(next);
        return { type: 'written', path: next, renamed: true };
      }
    }
  }

  /** Whether files can be written into `path` (an export's destination): not under a read-only folder. */
  writable(path: string) {
    return !this.readOnly.some((r) => path === r || path.startsWith(`${r}/`));
  }

  /** The drive holding `path`, if it's one that can be disconnected. */
  private drive(path: string) {
    return [...this.disconnected].find((d) => path === d || path.startsWith(`${d}/`));
  }

  isOnline(path: string) {
    return !this.drive(path);
  }

  /** Plug in the drive holding `path`. */
  connect(path: string) {
    const d = this.drive(path);
    if (d) this.disconnected.delete(d);
  }

  /** The drive holding `path`, plugged in under another name: its folders move to `to`. */
  renameDrive(path: string, to: string) {
    const d = this.drive(path);
    if (!d) return;
    this.disconnected.delete(d);
    for (const [p, f] of [...this.folders]) {
      if (!p.startsWith(`${d}/`)) continue;
      this.folders.delete(p);
      this.folders.set(`${to}${p.slice(d.length)}`, f);
    }
  }

  /** A copy of the folder at `from`'s RAW files, without its saved state, at `to`. */
  copyRawFiles(from: string, to: string) {
    const files = this.folders.get(from)?.file.scan.frames.map((x) => x.file);
    if (files) this.rawOnly.set(to, files);
  }

  /** A folder as the shell reads it for a relink: its RAW files and its saved state. */
  found(path: string): FoundFolder {
    const f = this.read(path);
    const files = f ? f.file.scan.frames.map((x) => x.file) : (this.rawOnly.get(path) ?? []);
    const state: FoundFolder['state'] = f
      ? { type: 'saved', scan: { file: f.file, variants: [...f.variants.values()] } }
      : { type: 'fresh' };
    return { path, files: rawFiles(files), state };
  }

  exists(path: string) {
    return !!this.read(path) || this.rawOnly.has(path);
  }

  /** A scan folder's documents, whether or not its drive is connected (as cached). */
  folder(path: string): ScanFolder | undefined {
    return this.folders.get(path);
  }

  /** Damage the saved state of the scan folder at `path`, and its `.bak`. */
  damage(path: string) {
    this.damaged.add(path);
  }

  /** The file that's damaged in the folder at `path`, if its saved state is. */
  damagedFile(path: string) {
    return this.damaged.has(path) ? `${path}/.halid/scan.json` : undefined;
  }

  /**
   * "Start over": the folder's saved state moved aside as `as`, nothing
   * deleted, so it reads as having none, numbered when the name is taken.
   * Returns the name it got.
   */
  setAside(path: string, as: string): string | null {
    const f = this.folders.get(path);
    const damaged = this.damaged.delete(path);
    if (!f && !damaged) return null;
    const kept = this.earlier.get(path) ?? new Map();
    const suffix = as;
    let name = suffix;
    for (let n = 2; kept.has(name); n++) name = `${suffix}-${n}`;
    kept.set(name, damaged || !f ? 'damaged' : { file: f.file, variants: new Map(f.variants) });
    this.earlier.set(path, kept);
    f?.variants.clear();
    return name;
  }

  /** The settings set aside in a scan's folder, as the shell reads them: the newest first. */
  earlierSettings(path: string): EarlierSettings[] {
    return [...(this.earlier.get(path) ?? [])].reverse().map(([name, kept]) => ({
      name,
      settings:
        kept === 'damaged'
          ? { type: 'unreadable', problem: { type: 'damaged', file: `${path}/.halid.${name}/scan.json` } }
          : { type: 'saved', scan: brief(kept.file), saved: SAVED_AT },
    }));
  }

  /**
   * Bring back the settings set aside as `name` (FR-DATA-08): the folder's
   * own set aside in their place first. Returns the name those got, or
   * undefined when there are none of that name that can be read.
   */
  bringBack(path: string, name: string): string | null | undefined {
    const back = this.earlier.get(path)?.get(name);
    const f = this.folders.get(path);
    if (!back || back === 'damaged' || !f) return undefined;
    // As halid-io's bring back does, the scan's own settings are kept as "previous".
    const own = this.setAside(path, 'previous');
    this.earlier.get(path)?.delete(name);
    f.file = back.file;
    f.variants = back.variants;
    return own;
  }

  /** The settings a scan's folder has, as an import's listing tells them. */
  settings(path: string): FolderSettings | null {
    const damaged = this.damagedFile(path);
    if (damaged) return { type: 'unreadable', problem: { type: 'damaged', file: damaged } };
    const f = this.read(path)?.file;
    return f ? { type: 'saved', scan: brief(f), saved: SAVED_AT } : null;
  }

  /**
   * A folder's RAW files as the shell reads them for an import (FR-IMP-02):
   * a sample's, or a scan folder's, whose files say nothing of themselves.
   */
  glances(path: string): RawGlance[] | undefined {
    const sample = this.samples.get(path);
    if (sample) return sample.files;
    return this.read(path)?.file.scan.frames.map((x) => ({
      name: x.file,
      camera: null,
      captured: null,
      exposure: null,
      unevenness: null,
    }));
  }

  /** A scan folder's documents, if it can be read now. */
  read(path: string): ScanFolder | undefined {
    return this.isOnline(path) ? this.folders.get(path) : undefined;
  }

  /** Where a scan's folder is, by the library. */
  pathOf(scan: ScanId): string | undefined {
    return findScan(this.library, scan)?.entry.path;
  }

  /** A folder about to be imported. */
  sample(path: string) {
    return this.samples.get(path);
  }

  /** The folders about to be imported, in the seed's order. */
  samplePaths() {
    return [...this.samples.keys()];
  }

  /**
   * The folders beside one to import, its own among them, as the shell
   * reads them: the sample and scan folders on the disk in the same parent,
   * each with its RAW files.
   */
  beside(path: string): Neighbour[] {
    const parent = parentOf(path);
    const counts = new Map<string, number>();
    for (const [p, s] of this.samples) counts.set(p, s.files.length);
    for (const p of this.folders.keys()) {
      const files = this.read(p)?.file.scan.frames.length;
      if (files !== undefined) counts.set(p, files);
    }
    return [...counts].filter(([p]) => parentOf(p) === parent).map(([p, files]) => ({ path: p, files }));
  }

  /** What a folder's RAW files look like to the mock: a sample's, or a scan folder's. */
  pixelsOf(path: string): PixelKeys | undefined {
    return this.samples.get(path)?.pixels ?? this.read(path)?.pixels;
  }

  write(doc: Doc) {
    switch (doc.type) {
      case 'library':
        this.library = doc.file.rolls;
        break;
      case 'customStocks':
        this.customStocks = doc.file.stocks;
        break;
      case 'setups':
        this.setups = doc.file.setups;
        break;
      case 'recipes':
        this.recipes = doc.file;
        break;
      case 'exportPresets':
        this.exportPresets = doc.file.presets;
        break;
      case 'preferences':
        this.preferences = doc.file.preferences;
        break;
      case 'keyMap':
        this.keymap = doc.file.overrides;
        break;
      case 'scan': {
        this.rawOnly.delete(doc.folder);
        const known = this.folders.get(doc.folder) ?? this.copied(doc.file.scan.id);
        const pixels = known?.pixels ?? this.samples.get(doc.folder)?.pixels ?? { photo: '', pixels: '' };
        this.folders.set(doc.folder, { file: doc.file, variants: known?.variants ?? new Map(), pixels });
        break;
      }
      case 'variant':
        this.folders.get(doc.folder)?.variants.set(doc.variant.variant.id, doc.variant);
        break;
    }
  }

  /** The scan's folder anywhere: its pixels, for a copy of its RAW files that gets its state. */
  private copied(scan: ScanId): ScanFolder | undefined {
    const f = [...this.folders.values()].find((x) => x.file.scan.id === scan);
    return f && { ...f, variants: new Map() };
  }

  deleteVariant(folder: string, variant: string) {
    this.folders.get(folder)?.variants.delete(variant);
  }
}
