// The mock's file system: the documents the app would keep on disk (SPEC
// §9.6), changed only by the core's effects, and drives that can be
// disconnected. It starts from the sample library in src/mock/seed.ts.
import type {
  Doc,
  FolderListing,
  Preferences,
  RollEntry,
  ScanFile,
  ScanId,
  ScanSetup,
  Stock,
  Variant,
} from '../contract.gen';
import type { PixelKeys } from '../../mock/preview';
import { SETUPS, type Seed } from '../../mock/seed';

/** A scan folder: `scan.json`, its variants, and what its RAW files look like to the mock. */
export interface ScanFolder {
  file: ScanFile;
  variants: Map<string, Variant>;
  pixels: PixelKeys;
}

export class MockDisk {
  library: RollEntry[];
  customStocks: Stock[] = [];
  setups: ScanSetup[] = SETUPS;
  /** None saved yet: the core's defaults. */
  preferences: Preferences | undefined;
  private folders = new Map<string, ScanFolder>();
  /** Folders of RAW files that haven't been imported. */
  private samples = new Map<string, { listing: FolderListing; pixels: PixelKeys }>();
  private disconnected: Set<string>;

  constructor(seed: Seed) {
    this.library = seed.rolls;
    for (const f of seed.folders)
      this.folders.set(f.path, {
        file: f.file,
        variants: new Map(f.variants.map((v) => [v.variant.id, v])),
        pixels: f.pixels,
      });
    for (const s of seed.samples) this.samples.set(s.listing.path, s);
    this.disconnected = new Set(seed.offline);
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

  /** A scan folder's documents, whether or not its drive is connected (as cached). */
  folder(path: string): ScanFolder | undefined {
    return this.folders.get(path);
  }

  /** A scan folder's documents, if it can be read now. */
  read(path: string): ScanFolder | undefined {
    return this.isOnline(path) ? this.folders.get(path) : undefined;
  }

  /** Where a scan's folder is, by the library. */
  pathOf(scan: ScanId): string | undefined {
    for (const r of this.library) for (const s of r.scans) if (s.id === scan) return s.path;
    return undefined;
  }

  /** A folder about to be imported. */
  sample(path: string) {
    return this.samples.get(path);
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
      case 'preferences':
        this.preferences = doc.file.preferences;
        break;
      case 'scan': {
        const known = this.folders.get(doc.folder);
        const pixels = known?.pixels ?? this.samples.get(doc.folder)?.pixels ?? { photo: '', pixels: '' };
        this.folders.set(doc.folder, { file: doc.file, variants: known?.variants ?? new Map(), pixels });
        break;
      }
      case 'variant':
        this.folders.get(doc.folder)?.variants.set(doc.variant.variant.id, doc.variant);
        break;
    }
  }

  deleteVariant(folder: string, variant: string) {
    this.folders.get(folder)?.variants.delete(variant);
  }
}
