// The import's folder step on the rendered app and the mock (FR-IMP-01):
// what the folder holds shows before anything is imported, and F chooses
// another, the picker opening beside the folder on show. The mock's
// picker finds its sample folders in turn.
import { act, render } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from '../../App';
import { backend } from '../../backend';
import { createMockBackend } from '../../backend/mock';
import { baseName } from '../../lib/paths';
import { startSession } from '../../store/session';
import { press, s, settle } from '../../test/edit';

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
      const reply = await backend().call({ type: 'scanFolder', path });
      return reply.type === 'folder' ? reply.listing : null;
    };
    const names = (from: number, n: number) =>
      Array.from({ length: n }, (_, i) => `DSC_${String(from + i).padStart(4, '0')}.NEF`);
    expect(await listing(EKTAR)).toEqual({
      path: EKTAR,
      files: names(1, 37),
      camera: 'Nikon Z 6II',
      captured: { first: '2026-09-22T14:02:11', last: '2026-09-22T15:40:37' },
      flatField: 'DSC_0001.NEF',
      settings: null,
      beside: expect.any(Array),
    });
    expect(await listing(PORTRA)).toEqual({
      path: PORTRA,
      files: names(101, 24),
      camera: 'Nikon Z 6II',
      captured: { first: '2026-10-04T10:12:40', last: '2026-10-04T10:51:02' },
      flatField: null,
      settings: null,
      beside: expect.any(Array),
    });
  });
});

describe('the import’s folder step', () => {
  it('shows each file’s own thumbnail in frame order, the flat-field marked', async () => {
    expect(thumbnails()).toEqual([]);
    await press('Enter');
    const shown = thumbnails();
    expect(shown.map((f) => f.title)).toEqual(s().imp.listing?.files);
    expect(shown).toHaveLength(37);
    expect(shown[0].parentElement?.textContent).toBe('FLAT-FIELD');
    expect(shown.slice(1).every((f) => f.parentElement?.textContent === '')).toBe(true);
    expect(shown[1].querySelector('img')?.getAttribute('src')).toBe(
      backend().previews.listed(EKTAR, 'DSC_0002.NEF').src,
    );
  });

  it('F chooses another folder, the picker opening beside the one on show', async () => {
    const choose = vi.spyOn(backend().platform, 'chooseFolder');
    await press('KeyF');
    expect(choose).toHaveBeenLastCalledWith(undefined);
    expect(s().imp.listing?.path).toBe(EKTAR);
    expect(document.body.textContent).toContain('Choose another folder…');
    await press('KeyF');
    expect(choose).toHaveBeenLastCalledWith({ near: EKTAR });
    expect(s().imp.listing?.path).toBe(PORTRA);
    expect(thumbnails().map((f) => f.title)).toEqual(s().imp.listing?.files);
    expect(thumbnails()).toHaveLength(24);
    // Only on the folder step: past it, the folder is chosen.
    await press('Enter');
    expect(s().imp.step).toBe('roll');
    await press('KeyF');
    expect(choose).toHaveBeenCalledTimes(2);
    expect(s().imp.listing?.path).toBe(PORTRA);
  });
});

describe('the folders beside it (FR-IMP-01)', () => {
  const names = () => s().imp.listing?.beside.map((f) => baseName(f.path));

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
    expect(s().imp.listing?.path).toBe(PORTRA);
    expect(thumbnails()).toHaveLength(24);
    // The last one: nowhere further.
    await press('KeyL');
    expect(s().imp.listing?.path).toBe(PORTRA);
    await press('KeyH');
    await press('ArrowLeft');
    expect(s().imp.listing?.path).toBe(CINESTILL);
    expect(page()).toContain('4 of 6 in Scans');
    expect(page()).toContain('IN YOUR LIBRARY');
    // Only on the folder step.
    await act(() => s().impSet({ step: 'roll' }));
    await press('ArrowRight');
    expect(s().imp.listing?.path).toBe(CINESTILL);
  });

  it('reads one folder at a time, and after it only the latest asked for', async () => {
    await press('Enter');
    const b = backend();
    const call = b.call.bind(b);
    let release = () => {};
    const held = new Promise<void>((r) => (release = r));
    const read: string[] = [];
    vi.spyOn(b, 'call').mockImplementation(async (command) => {
      if (command.type === 'scanFolder') {
        read.push(baseName(command.path));
        if (read.length === 1) await held;
      }
      return call(command);
    });
    // Holding ←: three folders back, while the first is still being read.
    for (let i = 0; i < 3; i++) await press('ArrowLeft');
    expect(s().imp.reading).toBe('/Users/eva/Scans/2026-07 hp5 b');
    expect(document.querySelector('[data-component="FolderContents"]')?.className).toContain('opacity-40');
    await act(async () => release());
    await settle();
    expect(read).toEqual(['2026-09 cinestill', '2026-07 hp5 b']);
    expect(s().imp).toMatchObject({ reading: null, listing: { path: '/Users/eva/Scans/2026-07 hp5 b' } });
  });
});
