// The import's folder step (FR-IMP-01) on the rendered app and the mock, whose picker finds its sample folders in turn.
import { act, cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from '../../App';
import { backend } from '../../backend';
import { createMockBackend } from '../../backend/mock';
import { baseName } from '../../lib/paths';
import { startSession } from '../../store/session';
import { useData } from '../../store/data';
import { d, press, s, settle } from '../../test/edit';

const EKTAR = '/Users/eva/Scans/2026-09-22 ektar';
const PORTRA = '/Users/eva/Scans/2026-10-04 portra';

const thumbnails = () => [
  ...document.querySelectorAll<HTMLElement>('[data-component="FolderContents"] [data-component="Frame"]'),
];

beforeEach(async () => {
  await startSession(() => createMockBackend());
  render(<App />);
  await settle();
  await press('Ctrl+KeyI');
});

describe('the mock’s sample folders, summed up by the core (FR-IMP-02)', () => {
  it('list as the app lists them: frame order, camera, capture times, the flat-field', async () => {
    const listing = async (path: string) => {
      await backend().call({ type: 'scanFolder', path });
      return d().importFolder.listing;
    };
    const names = (from: number, n: number) =>
      Array.from({ length: n }, (_, i) => `DSC_${String(from + i).padStart(4, '0')}.NEF`);
    expect(await listing(EKTAR)).toEqual({
      path: EKTAR,
      files: names(1, 37),
      camera: 'Nikon Z 6II',
      captured: { first: '2026-09-22T14:02:11', last: '2026-09-22T15:40:37' },
      // Its first capture's day (FR-LIB-05).
      scanDate: '2026-09-22',
      flatField: 'DSC_0001.NEF',
      // Its flat-field's exposure is its own: left out (FR-IMP-10).
      variedExposure: null,
      settings: null,
      answers: [],
      setAsideAs: null,
      beside: expect.any(Array),
    });
    const close = (v: number) => expect.closeTo(v, 5);
    expect(await listing(PORTRA)).toEqual({
      path: PORTRA,
      files: names(101, 24),
      camera: 'Nikon Z 6II',
      captured: { first: '2026-10-04T10:12:40', last: '2026-10-04T10:51:02' },
      scanDate: '2026-10-04',
      flatField: null,
      variedExposure: {
        time: { least: close(1 / 500), most: close(1 / 200) },
        aperture: { least: close(5.6), most: close(5.6) },
        iso: { least: 200, most: 200 },
      },
      settings: null,
      answers: [],
      setAsideAs: null,
      beside: expect.any(Array),
    });
  });
});

describe('the import’s folder step', () => {
  it('shows each file’s own thumbnail in frame order, the flat-field marked', async () => {
    expect(thumbnails()).toEqual([]);
    await press('Enter');
    const shown = thumbnails();
    expect(shown.map((f) => f.title)).toEqual(d().importFolder.listing?.files);
    expect(shown).toHaveLength(37);
    // Numbered in the edge print, as the frames the import makes; the flat-field isn't one.
    const edges = [...document.querySelectorAll('[data-component="FolderContents"] [data-part="edge"]')];
    expect(edges.map((e) => e.textContent)).toEqual([
      'FLAT-FIELD',
      ...Array.from({ length: 36 }, (_, i) => `${i + 1}`),
    ]);
    expect(shown[1].querySelector('img')?.getAttribute('src')).toBe(
      backend().previews.listed(EKTAR, 'DSC_0002.NEF').src,
    );
  });

  it('F chooses another folder, the picker opening beside the one on show', async () => {
    const choose = vi.spyOn(backend().platform, 'chooseFolder');
    await press('KeyF');
    expect(choose).toHaveBeenLastCalledWith(undefined);
    expect(d().importFolder.listing?.path).toBe(EKTAR);
    expect(document.body.textContent).toContain('Choose another folder…');
    await press('KeyF');
    expect(choose).toHaveBeenLastCalledWith({ near: EKTAR });
    expect(d().importFolder.listing?.path).toBe(PORTRA);
    expect(thumbnails().map((f) => f.title)).toEqual(d().importFolder.listing?.files);
    expect(thumbnails()).toHaveLength(24);
    // Only on the folder step: past it, the folder is chosen.
    // A repeat roll starts from the folder step (FR-IMP-11).
    await press('Enter');
    expect(s().imp.step).toBe('progress');
    await press('KeyF');
    expect(choose).toHaveBeenCalledTimes(2);
    expect(d().importFolder.listing?.path).toBe(PORTRA);
  });
});

describe('a roll that went in upside down (FR-GEO-12)', () => {
  const way = () =>
    within(screen.getByRole('radiogroup', { name: 'Which way up' })).getByRole('radio', { checked: true }).textContent;
  const turned = () => thumbnails().map((t) => t.classList.contains('rotate-180'));
  const summary = () => document.querySelector('[data-part="import-summary"]')!.textContent;

  it('is asked beside the folder’s frames, which turn with it, and the import starts the scan turned', async () => {
    await press('Enter'); // the folder: a repeat roll, on one page
    expect(way()).toContain('As scanned');
    expect(thumbnails()).toHaveLength(37);
    expect(turned().some(Boolean)).toBe(false);
    await press('KeyT');
    expect(way()).toContain('Upside down');
    expect(turned().every(Boolean)).toBe(true);
    expect(summary()).toContain('upside down');
    // The film side's pictures, on the setup step, show it too.
    await press('KeyU');
    const pictures = [...document.querySelectorAll<HTMLElement>('[data-component="FilmSidePicture"]')];
    expect(pictures.map((p) => p.dataset.turned)).toEqual(['true', 'true']);
    const sent = vi.spyOn(backend(), 'call');
    await press('Enter');
    await settle();
    expect(sent.mock.calls.find(([c]) => c.type === 'importScan')![0]).toMatchObject({ upsideDown: true });
  });

  it('is this roll’s answer: a folder beside it starts as scanned again', async () => {
    await press('Enter');
    await press('KeyT');
    expect(way()).toContain('Upside down');
    await press('ArrowRight');
    await settle();
    expect(way()).toContain('As scanned');
    expect(turned().some(Boolean)).toBe(false);
  });
});

describe('a roll scanned at different exposures (FR-IMP-10)', () => {
  const notice = () =>
    [...document.querySelectorAll('[data-component="Notice"]')].find((n) => n.textContent?.startsWith('EXPOSURE'))
      ?.textContent;

  it('is told on the folder step, with how it was exposed, and the import goes on', async () => {
    await press('Enter');
    expect(d().importFolder.listing?.path).toBe(EKTAR);
    expect(notice()).toBeUndefined();
    await press('KeyF');
    expect(d().importFolder.listing?.path).toBe(PORTRA);
    expect(notice()).toBe(
      'EXPOSUREThis roll was scanned at different exposures, 1/500–1/200 s at f/5.6, as when the camera chooses them. ' +
        'Halid follows each frame’s exposure, so it comes out as the film was exposed, but only to about a tenth of a ' +
        'stop. For the best result, scan in manual exposure, every frame at the same settings.',
    );
    // A warning, not a block.
    // A repeat roll starts from the folder step (FR-IMP-11).
    await press('Enter');
    expect(s().imp.step).toBe('progress');
  });
});

describe('the folders beside it (FR-IMP-01)', () => {
  const names = () => d().importFolder.listing?.beside.map((f) => baseName(f.path));

  const CINESTILL = '/Users/eva/Scans/2026-09 cinestill';
  const page = () => document.body.textContent ?? '';

  it('→ and ← (or l and h) step through them, each one’s frames showing', async () => {
    await press('Enter');
    // The library's scan folders beside the samples, an offline drive's not.
    expect(names()).toEqual([
      '2026-07 hp5 a',
      '2026-07 hp5 b',
      '2026-08 portra',
      '2026-09 cinestill',
      '2026-09-22 ektar',
      '2026-10-04 portra',
    ]);
    expect(page()).toContain('5 of 6 in Scans');
    await press('ArrowRight');
    expect(d().importFolder.listing?.path).toBe(PORTRA);
    expect(thumbnails()).toHaveLength(24);
    // The last one: nowhere further.
    await press('KeyL');
    expect(d().importFolder.listing?.path).toBe(PORTRA);
    await press('KeyH');
    await press('ArrowLeft');
    expect(d().importFolder.listing?.path).toBe(CINESTILL);
    expect(page()).toContain('4 of 6 in Scans');
    expect(page()).toContain('IN YOUR LIBRARY');
    // Only on the folder step.
    await act(() => s().impSet({ step: 'roll' }));
    await press('ArrowRight');
    expect(d().importFolder.listing?.path).toBe(CINESTILL);
  });
});

describe('a folder being read (#339)', () => {
  /** How long the mock takes to read each file, as the app does. */
  const GLANCE_MS = 20;
  const reading = () => document.querySelector('[data-component="FolderReading"]')?.textContent;
  const button = (text: string) => [...document.querySelectorAll('button')].find((b) => b.textContent === text);
  const HP5_B = '/Users/eva/Scans/2026-07 hp5 b';

  beforeEach(async () => {
    // The app again, on a mock whose folders take time to read.
    cleanup();
    vi.useFakeTimers();
    await startSession(() => createMockBackend({ glanceMs: GLANCE_MS }));
    render(<App />);
    await settle();
    await press('Ctrl+KeyI');
  });
  afterEach(() => vi.useRealTimers());

  it('says so at once, and how far it has got, until its frames show', async () => {
    await press('Enter');
    expect(document.body.textContent).toContain(EKTAR);
    expect(reading()).toBe('Reading 0 of 37 RAW files');
    expect(thumbnails()).toEqual([]);
    expect(button('Reading…')).toBeDefined();
    // Nothing to go on with until it's read.
    await press('Enter');
    expect(s().imp.step).toBe('folder');
    await act(() => vi.advanceTimersByTimeAsync(GLANCE_MS * 10));
    expect(reading()).toBe('Reading 10 of 37 RAW files');
    await act(() => vi.advanceTimersByTimeAsync(GLANCE_MS * 30));
    expect(reading()).toBeUndefined();
    expect(thumbnails()).toHaveLength(37);
    expect(s().imp.scanDate).toBe('22 Sep 2026');
    // A repeat roll starts from the folder step (FR-IMP-11).
    await press('Enter');
    expect(s().imp.step).toBe('progress');
  });

  it('another chosen meanwhile is read instead, the folder on show dimmed until it comes', async () => {
    await press('Enter');
    await act(() => vi.advanceTimersByTimeAsync(GLANCE_MS * 40));
    const listed: string[] = [];
    const stop = useData.subscribe((now, was) => {
      const l = now.importFolder.listing;
      if (l && l !== was.importFolder.listing) listed.push(baseName(l.path));
    });
    // Holding ←: three folders back, before the first has been read.
    for (let i = 0; i < 3; i++) await press('ArrowLeft');
    expect(d().importFolder.reading?.path).toBe(HP5_B);
    expect(d().importFolder.listing?.path).toBe(EKTAR);
    expect(document.querySelector('[data-component="FolderContents"]')?.parentElement?.className).toContain(
      'opacity-40',
    );
    await act(() => vi.advanceTimersByTimeAsync(GLANCE_MS * 40));
    stop();
    expect(listed).toEqual(['2026-07 hp5 b']);
    expect(d().importFolder).toMatchObject({ reading: null, listing: { path: HP5_B } });
  });

  it('a new import lets it go: a read under way stops, and lists nothing', async () => {
    await press('Enter');
    await act(() => vi.advanceTimersByTimeAsync(GLANCE_MS * 5));
    await press('Ctrl+KeyI');
    expect(d().importFolder).toEqual({ reading: null, listing: null });
    expect(document.body.textContent).toContain('No folder chosen');
    await act(() => vi.advanceTimersByTimeAsync(GLANCE_MS * 40));
    expect(d().importFolder).toEqual({ reading: null, listing: null });
  });
});
