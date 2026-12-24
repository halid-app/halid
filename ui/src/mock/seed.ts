// The mock's disk: five sample rolls (§9.6), and folders of RAW files to import.
import type {
  ExportFailure,
  Exposure,
  FilmType,
  FlatWarning,
  FrameEdit,
  FrameState,
  LabCorrection,
  RawGlance,
  RollEntry,
  RollMeta,
  ScanFile,
  ScanSetup,
  Stock,
  Variant,
} from '../backend/contract.gen';
import { SCHEMA_VERSION } from '../backend/contract.gen';
import { mockPixels, type PixelKeys } from './preview';
import { hash, rng } from './rng';

const ZERO: LabCorrection = { d: 0, c: 0, m: 0, y: 0, k: 0, s: 0 };

// `0 - x`, not `-x`: negating a zero would store -0.
const neutralise = (c: LabCorrection): LabCorrection => ({
  d: 0 - c.d,
  c: 0 - c.c,
  m: 0 - c.m,
  y: 0 - c.y,
  k: 0 - c.k,
  s: 0 - c.s,
});

const edit = (state: FrameState, lab: LabCorrection = ZERO): FrameEdit => ({
  state,
  // The sample's skipped frames are the operator's.
  skipBy: state === 'skipped' ? 'operator' : 'nobody',
  lab,
  levels: null,
  fineTune: { black: [0, 0, 0], white: [0, 0, 0], linked: true },
  geometry: { corners: null, perspective: 'auto', straighten: 0, crop: null, rotate90: 0, flip: false },
});

const frameId = (index: number) => `f${String(index).padStart(3, '0')}`;
const rawFile = (index: number) => `DSC_${String(index).padStart(4, '0')}.NEF`;

const stock = (id: string, name: string, process: Stock['process']): Stock => ({ id, name, process, iso: 400 });

const FLATS = '/Users/eva/Scans/flats';

/** The last used first. */
export const SETUPS: ScanSetup[] = [
  {
    id: 'led',
    name: 'Copy stand · LED panel · 60mm macro 1:1',
    flatField: `${FLATS}/flat_2026-08.NEF`,
    lens: 'Nikkor 60mm f/2.8 Micro',
    magnification: 1,
    k1: 0.004,
    mirrored: false,
    edits: 0,
  },
  {
    id: 'valoi',
    name: 'Copy stand · Valoi',
    flatField: null,
    lens: 'Sigma 70mm f/2.8 Macro',
    magnification: 0.9,
    k1: -0.002,
    mirrored: false,
    edits: 0,
  },
  {
    id: 'old',
    name: 'Old light box',
    flatField: `${FLATS}/flat_old.NEF`,
    lens: 'Nikkor 55mm f/3.5 Micro',
    magnification: 0.8,
    k1: 0.011,
    // Film loaded emulsion side to the camera: its scans are flipped back.
    mirrored: true,
    edits: 0,
  },
];

export interface MockFlat {
  peak: number;
  warnings: FlatWarning[];
}

/** Any other RAW file is a good one. */
export const FLAT_FILES: Readonly<Record<string, MockFlat | 'missing'>> = {
  [`${FLATS}/flat_2026-08.NEF`]: { peak: 0.72, warnings: [] },
  [`${FLATS}/flat_old.NEF`]: { peak: 1, warnings: [{ type: 'clipped', fraction: 0.031 }] },
  // Portra's first scan was made with this one, since moved.
  [`${FLATS}/flat_2026-08-21.NEF`]: 'missing',
  [`${FLATS}/flat_2026-10-02.NEF`]: {
    peak: 0.41,
    warnings: [
      { type: 'underexposed', brightest: 0.41 },
      { type: 'orientationMismatch', flat: [4024, 6048], roll: [6048, 4024] },
    ],
  },
  [`${FLATS}/flat_2026-10-02b.NEF`]: { peak: 0.72, warnings: [] },
};

/** The file picker offers them in turn. */
export const PICKED_FLATS = [`${FLATS}/flat_2026-10-02.NEF`, `${FLATS}/flat_2026-10-02b.NEF`];

export const SCAN_CAMERA = 'Nikon Z 6II';

export interface SeedFolder {
  path: string;
  file: ScanFile;
  variants: Variant[];
  pixels: PixelKeys;
}

export interface SampleFolder {
  path: string;
  files: RawGlance[];
  pixels: PixelKeys;
}

/** A capture time, "2026-09-22T14:02:11", in seconds since midnight. */
const seconds = (t: string) =>
  t
    .slice(11)
    .split(':')
    .reduce((s, part) => s * 60 + Number(part), 0);
const pad = (n: number) => String(n).padStart(2, '0');

const exposed = (per: number, f: number): Exposure => ({ time: 1 / per, aperture: f, iso: 200 });

/** Shot at even steps from `from` to `to`, the same day; the one numbered `flat` is a flat-field. */
function sampleFiles(
  first: number,
  n: number,
  from: string,
  to: string,
  exposure: (file: number) => Exposure,
  flat?: number,
): RawGlance[] {
  const [start, end] = [seconds(from), seconds(to)];
  return Array.from({ length: n }, (_, i) => {
    const t = Math.round(start + ((end - start) * i) / Math.max(1, n - 1));
    const at = `${from.slice(0, 11)}${pad(Math.floor(t / 3600))}:${pad(Math.floor(t / 60) % 60)}:${pad(t % 60)}`;
    return {
      name: rawFile(first + i),
      camera: SCAN_CAMERA,
      captured: at,
      exposure: exposure(first + i),
      unevenness: first + i === flat ? 0.01 : 0.2,
    };
  });
}

/** Aperture priority: the camera chose each frame's (FR-IMP-10). */
const METERED = [exposed(320, 5.6), exposed(250, 5.6), exposed(400, 5.6), exposed(200, 5.6), exposed(500, 5.6)];

export interface Seed {
  rolls: RollEntry[];
  folders: SeedFolder[];
  samples: SampleFolder[];
  /** Scan folders with saved state the library doesn't list (FR-LIB-15). */
  share: SeedFolder[];
  /** Folders whose saved state can't be read. */
  damaged: string[];
  offline: string[];
  readOnly: string[];
  exported: string[];
  failing: Record<string, ExportFailure>;
}

interface ScanSpec {
  id: string;
  path: string;
  date: string;
  setup: string;
  /** Its copy of the setup has this flat-field instead: one since moved. */
  flat?: string;
  frames: number;
  pixels: PixelKeys;
  /** `accepted`: [from, to), from 0. */
  variants: { id: string; name: string; accepted?: [number, number]; activeFrame: number }[];
}

interface RollSpec extends Omit<RollMeta, 'stock'> {
  stock: Stock;
  film: FilmType;
  pick: [scan: string, variant: string];
  scans: ScanSpec[];
}

const keys = (photo: string, pixels = photo): PixelKeys => ({ photo, pixels });

/** Frames the mock's detection is unsure of, by their pixels: CineStill's dark night frame, and the import's 22. */
export const UNSURE: Readonly<Record<string, readonly number[]>> = { cs: [22], ek: [22] };

const ROLLS: RollSpec[] = [
  {
    id: 'cs',
    name: 'CineStill 400D · Sep 2026',
    stock: stock('cinestill-400d', 'CineStill 400D', 'c41'),
    film: 'c41',
    format: '35mm',
    shot: { start: '2026-09-05', end: '2026-09-09' },
    camera: 'Leica M6',
    lens: 'Summicron 35mm f/2',
    notes: 'Night walks, Rotterdam. Box speed.',
    pick: ['cs-1', 'default'],
    scans: [
      {
        id: 'cs-1',
        path: '/Users/eva/Scans/2026-09 cinestill',
        date: '2026-09-24',
        setup: 'valoi',
        frames: 36,
        pixels: keys('cs'),
        // Frames 1–15 accepted but for 3 (skipped), 16 corrected: see `cineStill`.
        variants: [{ id: 'default', name: 'neutral', activeFrame: 16 }],
      },
    ],
  },
  {
    id: 'pt',
    name: 'Portra 400 · Aug 2026',
    stock: stock('kodak-portra-400', 'Kodak Portra 400', 'c41'),
    film: 'c41',
    format: '35mm',
    shot: { start: '2026-08-12', end: '2026-08-19' },
    camera: 'Nikon FM2',
    lens: 'Nikkor 50mm f/1.8',
    notes: 'Coast trip. Metered for the shadows.',
    pick: ['pt-2', 'default'],
    scans: [
      {
        id: 'pt-1',
        path: '/Users/eva/Scans/2026-08 portra/first scan',
        date: '2026-08-21',
        setup: 'old',
        flat: `${FLATS}/flat_2026-08-21.NEF`,
        frames: 36,
        pixels: keys('pt', 'pt-scan1'),
        variants: [{ id: 'default', name: 'default', accepted: [0, 36], activeFrame: 1 }],
      },
      {
        id: 'pt-2',
        path: '/Users/eva/Scans/2026-08 portra',
        date: '2026-09-02',
        setup: 'led',
        frames: 36,
        pixels: keys('pt'),
        variants: [
          { id: 'default', name: 'neutral', accepted: [0, 36], activeFrame: 1 },
          { id: 'v-warm', name: 'warm', accepted: [0, 12], activeFrame: 13 },
        ],
      },
    ],
  },
  {
    id: 'hp',
    name: 'HP5 · 3 Jul 2026',
    seq: 1,
    stock: stock('ilford-hp5-plus', 'Ilford HP5 Plus', 'bw'),
    film: 'bw',
    format: '6x6',
    shot: { start: '2026-07-03' },
    camera: 'Hasselblad 500C/M',
    lens: 'Planar 80mm f/2.8',
    notes: 'Morning market. Rated 800, pushed one stop.',
    pick: ['hp-1', 'default'],
    scans: [
      {
        id: 'hp-1',
        path: '/Users/eva/Scans/2026-07 hp5 a',
        date: '2026-07-08',
        setup: 'led',
        frames: 12,
        pixels: keys('hp'),
        variants: [{ id: 'default', name: 'default', accepted: [0, 12], activeFrame: 1 }],
      },
    ],
  },
  {
    id: 'hp2',
    name: 'Harbour',
    seq: 2,
    stock: stock('ilford-hp5-plus', 'Ilford HP5 Plus', 'bw'),
    film: 'bw',
    format: '6x6',
    shot: { start: '2026-07-03' },
    camera: 'Rolleiflex 2.8F',
    lens: 'Planar 80mm f/2.8',
    notes: 'Afternoon at the harbour. Box speed, orange filter.\nLast two frames light-struck.',
    pick: ['hp2-1', 'default'],
    scans: [
      {
        id: 'hp2-1',
        path: '/Users/eva/Scans/2026-07 hp5 b',
        date: '2026-07-09',
        setup: 'led',
        frames: 12,
        pixels: keys('hp2'),
        variants: [{ id: 'default', name: 'default', accepted: [0, 8], activeFrame: 9 }],
      },
    ],
  },
  {
    id: 'tx',
    name: 'Tri-X · Jun 2026',
    stock: stock('kodak-tri-x-400', 'Kodak Tri-X 400', 'bw'),
    film: 'bw',
    format: '35mm',
    shot: { start: '2026-06-01', end: '2026-06-06' },
    camera: 'Olympus OM-1',
    lens: 'Zuiko 50mm f/1.4',
    notes: '',
    pick: ['tx-1', 'default'],
    scans: [
      {
        id: 'tx-1',
        path: '/Volumes/ARCHIVE-02/2026/trix-june',
        date: '2026-06-10',
        setup: 'led',
        frames: 36,
        pixels: keys('tx'),
        variants: [{ id: 'default', name: 'default', accepted: [0, 36], activeFrame: 1 }],
      },
    ],
  },
  {
    // On the same drive as Tri-X: "Locate…" finds it too once the drive is.
    id: 'gd',
    name: 'Gold 200 · May 2026',
    stock: { ...stock('kodak-gold-200', 'Kodak Gold 200', 'c41'), iso: 200 },
    film: 'c41',
    format: '35mm',
    shot: { start: '2026-05-14', end: '2026-05-16' },
    camera: 'Nikon FM2',
    lens: 'Nikkor 50mm f/1.8',
    notes: '',
    pick: ['gd-1', 'default'],
    scans: [
      {
        id: 'gd-1',
        path: '/Volumes/ARCHIVE-02/2026/gold-may',
        date: '2026-05-20',
        setup: 'led',
        frames: 36,
        pixels: keys('gd'),
        variants: [{ id: 'default', name: 'default', accepted: [0, 36], activeFrame: 1 }],
      },
    ],
  },
];

/** A share holding scan folders (FR-LIB-15). */
export const SHARE = '/Volumes/NAS/Film';

/** Rolls kept on the share that the library doesn't have. */
const ON_SHARE: RollSpec[] = [
  {
    id: 'nas-p1',
    name: 'Portra 160 · Mar 2026',
    stock: stock('kodak-portra-160', 'Kodak Portra 160', 'c41'),
    film: 'c41',
    format: '35mm',
    shot: { start: '2026-03-08', end: '2026-03-14' },
    camera: 'Nikon FM2',
    lens: 'Nikkor 50mm f/1.8',
    notes: '',
    pick: ['nas-p1-1', 'default'],
    scans: [
      {
        id: 'nas-p1-1',
        path: `${SHARE}/2026/03 portra`,
        date: '2026-03-20',
        setup: 'led',
        frames: 36,
        pixels: keys('pt', 'nas-p1'),
        variants: [{ id: 'default', name: 'default', accepted: [0, 36], activeFrame: 1 }],
      },
      {
        id: 'nas-p1-2',
        path: `${SHARE}/2026/03 portra/rescan`,
        date: '2026-04-02',
        setup: 'led',
        frames: 36,
        pixels: keys('pt', 'nas-p1b'),
        variants: [{ id: 'default', name: 'default', accepted: [0, 10], activeFrame: 11 }],
      },
    ],
  },
  {
    id: 'nas-hp',
    name: 'HP5 · Feb 2026',
    stock: stock('ilford-hp5-plus', 'Ilford HP5 Plus', 'bw'),
    film: 'bw',
    format: '6x6',
    shot: { start: '2026-02-11' },
    camera: 'Hasselblad 500C/M',
    lens: 'Planar 80mm f/2.8',
    notes: '',
    pick: ['nas-hp-1', 'default'],
    scans: [
      {
        id: 'nas-hp-1',
        path: `${SHARE}/2026/02 hp5`,
        date: '2026-02-15',
        setup: 'led',
        frames: 12,
        pixels: keys('hp', 'nas-hp'),
        variants: [{ id: 'default', name: 'default', accepted: [0, 12], activeFrame: 1 }],
      },
    ],
  },
];

/** On the share too: a copy of a library scan, and Tri-X, offline in the library, moved there. */
const COPIED_TO_SHARE: Record<string, string> = {
  'cs-1': `${SHARE}/backup/2026-09 cinestill`,
  'tx-1': `${SHARE}/2026/06 trix`,
};

/** On the share, saved state that can't be read (NFR-REL-02). */
const DAMAGED_ON_SHARE = `${SHARE}/2025/12 damaged`;

const cineStill = (i: number, cast: LabCorrection): FrameEdit =>
  i === 2
    ? edit('skipped')
    : i < 15
      ? edit('accepted', neutralise(cast))
      : i === 15
        ? edit('corrected', { d: 2, c: 0, m: -1, y: 0, k: 0, s: 0 })
        : edit('auto');

const rollMeta = ({ id, name, stock, format, shot, seq, camera, lens, notes }: RollSpec): RollMeta => ({
  id,
  name,
  stock,
  format,
  shot,
  seq,
  camera,
  lens,
  notes,
});

function folder(roll: RollSpec, s: ScanSpec): SeedFolder {
  const film = roll.film;
  const frames = Array.from({ length: s.frames }, (_, i) => ({
    id: frameId(i + 1),
    file: rawFile(i + 1),
    index: i + 1,
  }));
  const casts = mockPixels(s.pixels.pixels, s.frames, film === 'bw').map((p) => p.cast);
  const variants = s.variants.map((v): Variant => {
    const [from, to] = v.accepted ?? [0, 0];
    const edits = casts.map((cast, i) =>
      roll.id === 'cs' ? cineStill(i, cast) : i >= from && i < to ? edit('accepted', neutralise(cast)) : edit('auto'),
    );
    return {
      variant: { id: v.id, name: v.name, filmType: film, bwSource: 'luminance' },
      base: { mode: 'auto', rgb: [0.842, 0.463, 0.271] },
      levels: {
        mode: 'roll',
        clipLow: 0.001,
        clipHigh: 0.001,
        roll: { lo: [0.02, 0.03, 0.05], hi: [1.21, 1.38, 1.52] },
      },
      strip: { activeFrame: v.activeFrame },
      frames: Object.fromEntries(edits.map((e, i) => [frameId(i + 1), e])),
    };
  });
  return {
    path: s.path,
    // Every scan folder carries a copy of its roll's metadata (FR-LIB-12).
    file: {
      schemaVersion: SCHEMA_VERSION,
      // Each scan keeps a copy of the setup it was made with (FR-LENS-02).
      scan: { id: s.id, scanDate: s.date, scanSetupId: s.setup, setup: copyOf(s), frames },
      roll: rollMeta(roll),
    },
    variants,
    pixels: s.pixels,
  };
}

function copyOf(s: ScanSpec): ScanSetup | null {
  const setup = SETUPS.find((x) => x.id === s.setup);
  return setup ? { ...setup, flatField: s.flat ?? setup.flatField } : null;
}

const ARCHIVE_STOCKS = [
  { stock: stock('kodak-portra-400', 'Kodak Portra 400', 'c41'), photo: 'pt' },
  { stock: stock('kodak-gold-200', 'Kodak Gold 200', 'c41'), photo: 'pt' },
  { stock: stock('fujifilm-c200', 'Fujifilm C200', 'c41'), photo: 'cs' },
  { stock: stock('cinestill-400d', 'CineStill 400D', 'c41'), photo: 'cs' },
  { stock: stock('kodak-tri-x-400', 'Kodak Tri-X 400', 'bw'), photo: 'tx' },
  { stock: stock('ilford-hp5-plus', 'Ilford HP5 Plus', 'bw'), photo: 'hp' },
] as const;
const ARCHIVE_CAMERAS = [
  { camera: 'Nikon FM2', lens: 'Nikkor 50mm f/1.8', format: '35mm', frames: 36 },
  { camera: 'Leica M6', lens: 'Summicron 35mm f/2', format: '35mm', frames: 36 },
  { camera: 'Olympus Pen F', lens: 'Zuiko 38mm f/1.8', format: 'half-frame', frames: 72 },
  { camera: 'Hasselblad 500C/M', lens: 'Planar 80mm f/2.8', format: '6x6', frames: 12 },
  { camera: 'Mamiya 7', lens: 'N 80mm f/4', format: '6x7', frames: 10 },
] as const;
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/** Older rolls, for trying the library at scale (NFR-PERF-08). */
function archive(n: number): RollSpec[] {
  const r = rng(hash('archive'));
  const pick = <T>(xs: readonly T[]) => xs[Math.floor(r() * xs.length)];
  const day = new Date(Date.UTC(2026, 4, 28));
  return Array.from({ length: n }, (_, i): RollSpec => {
    if (r() > 0.15) day.setUTCDate(day.getUTCDate() - 2 - Math.floor(r() * 5));
    const start = day.toISOString().slice(0, 10);
    const { stock: st, photo } = pick(ARCHIVE_STOCKS);
    const kit = pick(ARCHIVE_CAMERAS);
    const id = `a${i + 1}`;
    const accepted = Math.floor(r() * (kit.frames + 1));
    const drive = i % 8 === 7 ? '/Volumes/ARCHIVE-02' : '/Volumes/ARCHIVE-01';
    return {
      id,
      name: `${st.name.replace(/^(Kodak|Fujifilm|Ilford) /, '')} · ${MONTHS[day.getUTCMonth()]} ${day.getUTCFullYear()}`,
      stock: st,
      film: st.process === 'bw' ? 'bw' : 'c41',
      format: kit.format,
      shot: { start },
      camera: kit.camera,
      lens: kit.lens,
      notes: i % 5 === 0 ? 'From the archive.' : '',
      pick: [`${id}-1`, 'default'],
      scans: [
        {
          id: `${id}-1`,
          path: `${drive}/${start.slice(0, 4)}/${id}`,
          date: start,
          setup: pick(SETUPS).id,
          frames: kit.frames,
          pixels: keys(photo, id),
          variants: [{ id: 'default', name: 'default', accepted: [0, accepted], activeFrame: 1 }],
        },
      ],
    };
  });
}

export function seed(rolls = ROLLS.length): Seed {
  const specs = [...ROLLS, ...archive(Math.max(0, rolls - ROLLS.length))];
  const entries = specs.map((r): RollEntry => ({
    ...rollMeta(r),
    scans: r.scans.map((s) => ({ id: s.id, path: s.path })),
    pick: { scan: r.pick[0], variant: r.pick[1] },
  }));
  return {
    rolls: entries,
    folders: specs.flatMap((r) => r.scans.map((s) => folder(r, s))),
    share: [
      ...ON_SHARE.flatMap((r) => r.scans.map((s) => folder(r, s))),
      ...ROLLS.flatMap((r) =>
        r.scans.flatMap((s) => (COPIED_TO_SHARE[s.id] ? [folder(r, { ...s, path: COPIED_TO_SHARE[s.id] })] : [])),
      ),
    ],
    samples: [
      // Scanned in manual exposure, its flat-field at an exposure of its own.
      {
        path: '/Users/eva/Scans/2026-09-22 ektar',
        files: sampleFiles(
          1,
          37,
          '2026-09-22T14:02:11',
          '2026-09-22T15:40:37',
          (n) => (n === 1 ? exposed(500, 8) : exposed(250, 8)),
          1,
        ),
        pixels: keys('ek'),
      },
      // Another roll's, beside it: what "Choose another folder…" finds.
      {
        path: '/Users/eva/Scans/2026-10-04 portra',
        files: sampleFiles(101, 24, '2026-10-04T10:12:40', '2026-10-04T10:51:02', (n) => METERED[n % METERED.length]),
        pixels: keys('p4'),
      },
    ],
    damaged: [DAMAGED_ON_SHARE],
    offline: ['/Volumes/ARCHIVE-02'],
    readOnly: ['/Users/eva/Scans/2026-07 hp5 b'],
    exported: [
      '/Users/eva/Scans/2026-09 cinestill/export/dsc_0001.tif',
      '/Users/eva/Scans/2026-09 cinestill/export/dsc_0002.tif',
    ],
    failing: { '/Users/eva/Scans/2026-09 cinestill/export/dsc_0022.tif': { type: 'notWritten', problem: 'diskFull' } },
  };
}
