// Every scan under a folder (FR-LIB-15) on the rendered app and the mock backend, whose share holds two rolls,
// Tri-X moved there from its offline drive, a copy of CineStill and a folder whose settings can't be read.
import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { runCommand } from '../../commands';
import { createMockBackend } from '../../backend/mock';
import { startSession } from '../../store/session';
import { d, press, s, settle } from '../../test/edit';

const sheet = () => document.querySelector('[data-component="FindScansDialog"]')?.textContent ?? '';
const found = () =>
  [...document.querySelectorAll('[data-component="FoundScan"]')].map((e) => e.textContent?.replace(/\s+/g, ' '));

async function findOnShare() {
  render(<App />);
  await settle();
  runCommand('import.findScans');
  await settle();
  expect(s().overlay).toBe('findScans');
}

describe('Find scans in a folder…', () => {
  it('shows what it found, grouped by roll, and Add brings them in and relinks Tri-X', async () => {
    await findOnShare();
    expect(sheet()).toContain('/Volumes/NAS/Film');
    expect(sheet()).toContain('Portra 160 · Mar 2026');
    expect(sheet()).toContain('Tri-X · Jun 2026IN LIBRARY');
    expect(found()).toEqual([
      'ADD2026/02 hp512 frames · scanned 15 Feb 2026',
      'ADD2026/03 portra36 frames · scanned 20 Mar 2026',
      'ADD2026/03 portra/rescan36 frames · scanned 2 Apr 2026',
      'RELINK2026/06 trix36 frames · scanned 10 Jun 2026 · Offline in the library, last seen at /Volumes/ARCHIVE-02/2026/trix-june',
      'COPYbackup/2026-09 cinestill36 frames · scanned 24 Sep 2026 · The library has this scan at /Users/eva/Scans/2026-09 cinestill',
    ]);
    expect(sheet()).toContain('Can’t be read, so left as they are2025/12 damaged');
    expect(screen.getByRole('button', { name: /Add 3 scans and relink 1/ })).toBeTruthy();
    const before = d().order.length;
    await press('Enter');
    expect(sheet()).toContain('Added 3 scans, in 2 new rolls, and relinked 1 offline scan.');
    expect(d().order.length).toBe(before + 2);
    const portra = Object.values(d().rolls).find((r) => r.name === 'Portra 160 · Mar 2026')!;
    expect(portra.scans.map((x) => x.path)).toEqual([
      '/Volumes/NAS/Film/2026/03 portra',
      '/Volumes/NAS/Film/2026/03 portra/rescan',
    ]);
    expect(d().rolls.tx.scans[0].path).toBe('/Volumes/NAS/Film/2026/06 trix');
    expect(d().offline['tx-1']).toBeUndefined();
    await press('Escape');
    expect(s().overlay).toBeNull();
    expect(d().find).toBeNull();
  });

  it('on a new computer, brings every roll back from the share', async () => {
    await startSession(() => createMockBackend({ fresh: true }));
    render(<App />);
    await settle();
    await press('Escape');
    screen.getByRole('button', { name: 'Find scans in a folder…' }).click();
    await settle();
    expect(screen.getByRole('button', { name: /Add 5 scans/ })).toBeTruthy();
    await press('Enter');
    expect(sheet()).toContain('Added 5 scans, in 4 new rolls.');
    expect(d().order.length).toBe(4);
  });

  it('Esc closes it, and what it found goes', async () => {
    await findOnShare();
    expect(d().find).not.toBeNull();
    await press('Escape');
    expect(s().overlay).toBeNull();
    await settle();
    expect(d().find).toBeNull();
  });
});

describe('the import', () => {
  it('offers to find the scans in a folder with no RAW files of its own', async () => {
    render(<App />);
    await settle();
    s().goImport();
    await settle();
    await s().readFolder('/Volumes/NAS/Film');
    await settle();
    const button = screen.getByRole('button', { name: 'Find scans in Film…' });
    expect(document.body.textContent).toContain('Film has no RAW files of its own.');
    button.click();
    await settle();
    expect(s().overlay).toBe('findScans');
    expect(d().find?.root).toBe('/Volumes/NAS/Film');
  });
});
