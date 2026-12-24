// The documents the app would keep on disk (§9.6), changed only by the core's effects.
import type {
  Doc,
  EarlierSettings,
  ExistingScan,
  ExportFailure,
  ExportPreset,
  FolderSettings,
  FoundFolder,
  FrameOutcome,
  IfExists,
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
  SettingsFound,
  Stamp,
  Stamps,
  Stock,
  Variant,
} from '../contract.gen';
import { findScan } from '../../domain/rolls';
import { parentOf } from '../../lib/paths';
import type { PixelKeys } from '../../mock/preview';
import { SETUPS, type SampleFolder, type Seed } from '../../mock/seed';

export interface ScanFolder {
  file: ScanFile;
  variants: Map<string, Variant>;
  pixels: PixelKeys;
}

/** In seconds since 1970: 24 Sep 2026, 19:40 UTC. */
const SAVED_AT = 1790278800;

const brief = (f: ScanFile): ScanBrief => ({
  roll: f.roll.name,
  scan: f.scan.id,
  files: f.scan.frames.length,
  scanned: f.scan.scanDate ?? null,
});

export const rawFiles = (names: string[]): RawFile[] =>
  names.map((name) => ({ name, identity: { size: 0, captured: null } }));

export const filesOf = (file: ScanFile): RawFile[] => rawFiles(file.scan.frames.map((f) => f.file));

/** A file's content, as the engine's fingerprint tells it apart (FR-DATA-09): FNV-1a of its JSON. */
function stamp(content: ScanFile | Variant): Stamp {
  let h = 0x811c9dc5;
  for (const c of JSON.stringify(content)) h = Math.imul(h ^ c.charCodeAt(0), 0x01000193) >>> 0;
  return h.toString(16).padStart(8, '0');
}

const stampsOf = (f: ScanFolder): Stamps => ({
  scan: stamp(f.file),
  variants: Object.fromEntries([...f.variants].map(([id, v]) => [id, stamp(v)])),
});

/** What a write of a scan's file did: what the file holds now, or what it held that wasn't written over. */
export type Wrote = { stamp: Stamp } | { changed: Stamp };

export class MockDisk {
  library: RollEntry[];
  customStocks: Stock[] = [];
  setups: ScanSetup[] = SETUPS;
  recipes: Pick<RecipesFile, 'recipes' | 'byStock'> | undefined;
  exportPresets: ExportPreset[] = [];
  preferences: Preferences | undefined;
  keymap: KeyOverride[] = [];
  keymapFiles = new Map<string, KeyOverride[]>();
  private folders = new Map<string, ScanFolder>();
  private samples = new Map<string, SampleFolder>();
  private rawOnly = new Map<string, string[]>();
  private disconnected: Set<string>;
  private damaged = new Set<string>();
  /** By folder, then by name: "previous", "previous-2"… The newest last. */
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
    for (const f of seed.share)
      this.folders.set(f.path, {
        file: f.file,
        variants: new Map(f.variants.map((v) => [v.variant.id, v])),
        pixels: f.pixels,
      });
    for (const d of seed.damaged) this.damaged.add(d);
    for (const s of seed.samples) this.samples.set(s.path, s);
    this.disconnected = new Set(seed.offline);
    this.readOnly = seed.readOnly;
    this.exported = new Set(seed.exported);
    this.failing = seed.failing;
  }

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

  isExported(path: string) {
    return this.exported.has(path);
  }

  writable(path: string) {
    return !this.readOnly.some((r) => path === r || path.startsWith(`${r}/`));
  }

  private drive(path: string) {
    return [...this.disconnected].find((d) => path === d || path.startsWith(`${d}/`));
  }

  isOnline(path: string) {
    return !this.drive(path);
  }

  /** As the engine finds it: the drive not connected, or the folder itself. */
  goneFrom(path: string) {
    return this.drive(path) ?? path;
  }

  connect(path: string) {
    const d = this.drive(path);
    if (d) this.disconnected.delete(d);
  }

  moveAway(path: string) {
    this.folders.delete(path);
  }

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

  copyRawFiles(from: string, to: string) {
    const files = this.folders.get(from)?.file.scan.frames.map((x) => x.file);
    if (files) this.rawOnly.set(to, files);
  }

  found(path: string): FoundFolder {
    const f = this.read(path);
    const files = f ? f.file.scan.frames.map((x) => x.file) : (this.rawOnly.get(path) ?? []);
    const state: FoundFolder['state'] = f ? { type: 'saved', scan: this.existing(f) } : { type: 'fresh' };
    return { path, files: rawFiles(files), state };
  }

  /** Every folder with saved state under `root`, as the engine's walk finds them, and the folders it looks in (FR-LIB-15). */
  findScans(root: string): { looked: number; found: SettingsFound[] } {
    const under = (p: string) => (p === root || p.startsWith(`${root}/`)) && this.isOnline(p);
    const paths = [...new Set([...this.folders.keys(), ...this.damaged])].filter(under).sort();
    const found = paths.map((path): SettingsFound => {
      const settings = this.settings(path)!;
      const f = settings.type === 'saved' ? this.read(path)?.file : undefined;
      return { path, ids: f ? { roll: f.roll.id, scan: f.scan.id } : null, settings };
    });
    const looked = new Set([root]);
    for (const p of [...paths, ...this.samples.keys(), ...this.rawOnly.keys()].filter(under))
      for (let q = p; q.length > root.length; q = parentOf(q)) looked.add(q);
    return { looked: looked.size, found };
  }

  /** As an import reads it: its RAW files and its saved state, or why that can't be read. */
  readFound(path: string): FoundFolder {
    const damaged = this.damagedFile(path);
    if (!damaged) return this.found(path);
    return { path, files: [], state: { type: 'unreadable', problem: { type: 'damaged', file: damaged } } };
  }

  exists(path: string) {
    return !!this.read(path) || this.rawOnly.has(path);
  }

  /** Whether or not its drive is connected, as cached. */
  folder(path: string): ScanFolder | undefined {
    return this.folders.get(path);
  }

  /** Its `.bak` too. */
  damage(path: string) {
    this.damaged.add(path);
  }

  damagedFile(path: string) {
    return this.damaged.has(path) ? `${path}/.halid/scan.json` : undefined;
  }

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

  earlierSettings(path: string): EarlierSettings[] {
    return [...(this.earlier.get(path) ?? [])].reverse().map(([name, kept]) => ({
      name,
      settings:
        kept === 'damaged'
          ? { type: 'unreadable', problem: { type: 'damaged', file: `${path}/.halid.${name}/scan.json` } }
          : { type: 'saved', scan: brief(kept.file), saved: SAVED_AT },
    }));
  }

  /** The name the folder's own settings were set aside as; undefined when `name` can't be read. */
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

  settings(path: string): FolderSettings | null {
    const damaged = this.damagedFile(path);
    if (damaged) return { type: 'unreadable', problem: { type: 'damaged', file: damaged } };
    const f = this.read(path)?.file;
    return f ? { type: 'saved', scan: brief(f), saved: SAVED_AT } : null;
  }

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

  read(path: string): ScanFolder | undefined {
    return this.isOnline(path) ? this.folders.get(path) : undefined;
  }

  existing(f: ScanFolder): ExistingScan {
    return { file: f.file, variants: [...f.variants.values()], stamps: stampsOf(f) };
  }

  /** Its files as they are now; none when they can't be read. */
  stamps(path: string): Stamps | null {
    const f = this.read(path);
    return f ? stampsOf(f) : null;
  }

  /** As another computer saves a change to it: its first variant's first frame three steps darker. */
  changeElsewhere(path: string) {
    const f = this.folders.get(path);
    const [id, v] = f ? [...f.variants][0] : [];
    if (!f || !id || !v) return;
    const frames = Object.fromEntries(
      Object.entries(v.frames).map(([frame, edit], i) =>
        i === 0 ? [frame, { ...edit, lab: { ...edit.lab, d: edit.lab.d + 3 } }] : [frame, edit],
      ),
    );
    f.variants.set(id, { ...v, frames });
  }

  pathOf(scan: ScanId): string | undefined {
    return findScan(this.library, scan)?.entry.path;
  }

  sample(path: string) {
    return this.samples.get(path);
  }

  samplePaths() {
    return [...this.samples.keys()];
  }

  /** Its own among them. */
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

  pixelsOf(path: string): PixelKeys | undefined {
    return this.samples.get(path)?.pixels ?? this.read(path)?.pixels;
  }

  /** A scan's file is never written over one changed since `base` (FR-DATA-09). */
  write(doc: Doc): Wrote | null {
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
        const there = this.folders.get(doc.folder);
        if (there && doc.base !== null && stamp(there.file) !== doc.base) return { changed: stamp(there.file) };
        this.rawOnly.delete(doc.folder);
        const known = there ?? this.copied(doc.file.scan.id);
        const pixels = known?.pixels ?? this.samples.get(doc.folder)?.pixels ?? { photo: '', pixels: '' };
        this.folders.set(doc.folder, { file: doc.file, variants: known?.variants ?? new Map(), pixels });
        return { stamp: stamp(doc.file) };
      }
      case 'variant': {
        const f = this.folders.get(doc.folder);
        const there = f?.variants.get(doc.variant.variant.id);
        if (there && doc.base !== null && stamp(there) !== doc.base) return { changed: stamp(there) };
        f?.variants.set(doc.variant.variant.id, doc.variant);
        return f ? { stamp: stamp(doc.variant) } : null;
      }
    }
    return null;
  }

  /** For a copy of its RAW files that gets its state: its pixels. */
  private copied(scan: ScanId): ScanFolder | undefined {
    const f = [...this.folders.values()].find((x) => x.file.scan.id === scan);
    return f && { ...f, variants: new Map() };
  }

  deleteVariant(folder: string, variant: string) {
    this.folders.get(folder)?.variants.delete(variant);
  }
}
