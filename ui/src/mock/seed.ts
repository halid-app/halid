// Mock library, identical to the v3 prototype's sample data. The Tauri
// backend (SPEC §9.3 library commands) replaces it.
import type { FormatKey, Frame, Process, Roll, Steps } from '../domain/types';
import { hash, rng } from './rng';

export function makeFrames(key: string, n: number, bw: boolean): Frame[] {
  const r = rng(hash(key));
  const ri = (a: number, b: number) => a + Math.floor(r() * (b - a + 1));
  return Array.from({ length: n }, (_, i) => {
    // Draw order matters: it matches the prototype's so every cast agrees.
    const cast: Steps = {
      d: ri(-2, 2),
      c: bw ? 0 : ri(-3, 3),
      m: bw ? 0 : ri(-3, 3),
      y: bw ? 0 : ri(-3, 3),
      k: ri(-1, 1),
    };
    return { n: i + 1, steps: { d: 0, c: 0, m: 0, y: 0, k: 0 }, state: 'AUTO', mock: { cast, seed: ri(1, 99999) } };
  });
}

/** Steps that exactly cancel a frame's cast: what an operator would have dialled in. */
// `0 - x`, not `-x`: negating a zero would store -0.
const neutralise = (f: Frame): Steps => {
  const c = f.mock.cast;
  return { d: 0 - c.d, c: 0 - c.c, m: 0 - c.m, y: 0 - c.y, k: 0 - c.k };
};

const acceptFirst = (frames: Frame[], count: number): Frame[] =>
  frames.map((f, i) => (i < count ? { ...f, steps: neutralise(f), state: 'ACCEPTED' } : f));

const acceptAll = (frames: Frame[]) => acceptFirst(frames, frames.length);

export function seedRolls(): Roll[] {
  const cs = makeFrames('cs', 36, false).map((f, i): Frame => {
    if (i === 2) return { ...f, state: 'SKIPPED' };
    if (i < 15) return { ...f, steps: neutralise(f), state: 'ACCEPTED' };
    if (i === 15) return { ...f, steps: { d: 2, c: 0, m: -1, y: 0, k: 0 }, state: 'CORRECTED' };
    return f;
  });
  const harbour = acceptAll(makeFrames('hp2', 12, true)).map((f, i): Frame =>
    i >= 8 ? { ...f, steps: { d: 0, c: 0, m: 0, y: 0, k: 0 }, state: 'AUTO' } : f,
  );
  return [
    {
      id: 'cs',
      name: 'CineStill 400D · Sep 2026',
      stock: 'CineStill 400D',
      process: 'C-41',
      iso: 400,
      format: '35mm',
      bw: false,
      from: '5 Sep 2026',
      to: '9 Sep 2026',
      shotSort: '2026-09-05',
      camera: 'Leica M6',
      lens: 'Summicron 35mm f/2',
      notes: 'Night walks, Rotterdam. Box speed.',
      offline: false,
      path: '/Users/eva/Scans/2026-09 cinestill',
      levels: 'Roll',
      pick: { s: 0, v: 0 },
      scans: [
        {
          name: 'Scan 1',
          date: '24 Sep 2026',
          dateSort: '2026-09-24',
          setup: 'Copy stand · phone light',
          flat: false,
          variants: [{ name: 'neutral', frames: cs }],
        },
      ],
    },
    {
      id: 'pt',
      name: 'Portra 400 · Aug 2026',
      stock: 'Kodak Portra 400',
      process: 'C-41',
      iso: 400,
      format: '35mm',
      bw: false,
      from: '12 Aug 2026',
      to: '19 Aug 2026',
      shotSort: '2026-08-12',
      camera: 'Nikon FM2',
      lens: 'Nikkor 50mm f/1.8',
      notes: 'Coast trip. Metered for the shadows.',
      offline: false,
      path: '/Users/eva/Scans/2026-08 portra',
      levels: 'Roll',
      pick: { s: 0, v: 0 },
      scans: [
        {
          name: 'Scan 2',
          date: '2 Sep 2026',
          dateSort: '2026-09-02',
          setup: 'Macro 100 · LED panel · new flat',
          flat: true,
          variants: [
            { name: 'neutral', frames: acceptAll(makeFrames('pt', 36, false)) },
            { name: 'warm', frames: acceptFirst(makeFrames('pt', 36, false), 12) },
          ],
        },
        {
          name: 'Scan 1',
          date: '21 Aug 2026',
          dateSort: '2026-08-21',
          setup: 'First setup · window light',
          flat: true,
          variants: [{ name: 'default', frames: acceptAll(makeFrames('pt-scan1', 36, false)) }],
        },
      ],
    },
    {
      id: 'hp',
      name: 'HP5 · 3 Jul 2026',
      seq: 1,
      stock: 'Ilford HP5 Plus',
      process: 'B&W',
      iso: 400,
      format: '6x6',
      bw: true,
      from: '3 Jul 2026',
      to: '',
      shotSort: '2026-07-03',
      camera: 'Hasselblad 500C/M',
      lens: 'Planar 80mm f/2.8',
      notes: 'Morning market. Rated 800, pushed one stop.',
      offline: false,
      path: '/Users/eva/Scans/2026-07 hp5 a',
      levels: 'Roll',
      pick: { s: 0, v: 0 },
      scans: [
        {
          name: 'Scan 1',
          date: '8 Jul 2026',
          dateSort: '2026-07-08',
          setup: 'Macro 100 · LED panel',
          flat: true,
          variants: [{ name: 'default', frames: acceptAll(makeFrames('hp', 12, true)) }],
        },
      ],
    },
    {
      id: 'hp2',
      name: 'Harbour',
      seq: 2,
      stock: 'Ilford HP5 Plus',
      process: 'B&W',
      iso: 400,
      format: '6x6',
      bw: true,
      from: '3 Jul 2026',
      to: '',
      shotSort: '2026-07-03',
      camera: 'Rolleiflex 2.8F',
      lens: 'Planar 80mm f/2.8',
      notes: 'Afternoon at the harbour. Box speed, orange filter.\nLast two frames light-struck.',
      offline: false,
      path: '/Users/eva/Scans/2026-07 hp5 b',
      levels: 'Roll',
      pick: { s: 0, v: 0 },
      scans: [
        {
          name: 'Scan 1',
          date: '9 Jul 2026',
          dateSort: '2026-07-09',
          setup: 'Macro 100 · LED panel',
          flat: true,
          variants: [{ name: 'default', frames: harbour }],
        },
      ],
    },
    {
      id: 'tx',
      name: 'Tri-X · Jun 2026',
      stock: 'Kodak Tri-X 400',
      process: 'B&W',
      iso: 400,
      format: '35mm',
      bw: true,
      from: '1 Jun 2026',
      to: '6 Jun 2026',
      shotSort: '2026-06-01',
      camera: 'Olympus OM-1',
      lens: 'Zuiko 50mm f/1.4',
      notes: '',
      offline: true,
      path: '/Volumes/ARCHIVE-02/2026/trix-june',
      levels: 'Roll',
      pick: { s: 0, v: 0 },
      scans: [
        {
          name: 'Scan 1',
          date: '10 Jun 2026',
          dateSort: '2026-06-10',
          setup: 'Copy stand · LED panel',
          flat: true,
          variants: [{ name: 'default', frames: acceptAll(makeFrames('tx', 36, true)) }],
        },
      ],
    },
  ];
}

export type FlatChoice = 'auto' | 'pick' | 'none';

export interface ImportState {
  step: number;
  folder: string | null;
  mode: 'new' | 'existing';
  target: string;
  flat: FlatChoice;
  progress: number;
  stock: string;
  process: Process;
  iso: number;
  format: FormatKey;
  camera: string;
  lens: string;
  setup: string;
  from: string;
  to: string;
}

export const initialImport = (mode: ImportState['mode'] = 'new', target = 'pt'): ImportState => ({
  step: 0,
  folder: null,
  mode,
  target,
  flat: 'auto',
  progress: 0,
  stock: 'Kodak Ektar 100',
  process: 'C-41',
  iso: 100,
  format: '35mm',
  camera: 'Nikon F3',
  lens: 'Nikkor 50mm f/1.4',
  setup: 'Copy stand · LED panel',
  from: '20 Sep 2026',
  to: '21 Sep 2026',
});

/** What the backend's folder scan would report (SPEC §9.3 `import_scan`). */
export const MOCK_FOLDER = {
  path: '/Users/eva/Scans/2026-09-22 ektar',
  files: '38 RAW · NEF · Nikon Z 6II',
  captured: '22 Sep 2026 · 14:02 – 15:40',
  flatFile: 'DSC_0001.NEF',
  flatNote: 'DSC_0001.NEF (even, no detail)',
  frames: '36 · 1 leader to skip',
  frameCount: 36,
  scanDate: '22 Sep 2026',
  scanDateSort: '2026-09-22',
  shotSort: '2026-09-20',
};
