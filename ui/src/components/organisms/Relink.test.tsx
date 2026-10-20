// "Locate…" on the rendered app and the mock backend (FR-LIB-11): the mock's
// picker goes to v6's places in turn — a folder that holds another scan, the
// drive renamed, a copy of the RAW files alone, the drive reconnected. And
// the drive plugged back in while the window was away.
import { act, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { App } from '../../App';
import { backend } from '../../backend';
import { plugIn } from '../../backend/mock';
import { d, press, s, settle } from '../../test/edit';

const dialog = () => document.querySelector('[data-component="Dialog"]')?.textContent ?? '';

/** Tri-X's roll page: it's offline, on ARCHIVE-02 with Gold 200. */
async function triX() {
  render(<App />);
  await settle();
  await press('Shift+KeyG');
  await press('KeyK');
  await press('Enter');
  expect(s().rollId).toBe('tx');
  expect(screen.getByText('DRIVE NOT CONNECTED')).toBeTruthy();
}

const locate = async () => {
  screen.getByRole('button', { name: 'Locate…' }).click();
  await settle();
};

describe('Locate…', () => {
  it('refuses a folder that holds another scan, then finds the drive renamed, with Gold 200 on it', async () => {
    await triX();
    await locate();
    expect(dialog()).toContain('NOT THIS SCAN');
    expect(dialog()).toContain('This folder holds a different scan');
    expect(dialog()).toContain('ExpectedTri-X · Jun 2026 · Scan 1 — 36 RAW files, captured 10 Jun 2026');
    expect(dialog()).toContain('FoundHP5 · 3 Jul 2026 · Scan 1 — 12 RAW files, captured 8 Jul 2026');
    expect(dialog()).toContain('Folder/Users/eva/Scans/2026-07 hp5 a');
    // ↵: choose another folder.
    await press('Enter');
    expect(dialog()).toContain('RELINKEDTri-X · Jun 2026 is back online');
    expect(dialog()).toContain('1 other offline scan was found at the same new place and relinked too:');
    expect(dialog()).toContain('Gold 200 · May 2026 · Scan 1/Volumes/ARCHIVE-2026/2026/gold-may');
    expect(d().offline).toEqual({});
    await press('Enter');
    expect(s().overlay).toBeNull();
    expect(d().rolls.tx.scans[0].path).toBe('/Volumes/ARCHIVE-2026/2026/trix-june');
  });

  it('Import as a new scan instead: the folder, into this roll', async () => {
    await triX();
    await locate();
    screen.getByRole('button', { name: 'Import as a new scan instead' }).click();
    await settle();
    expect(s().screen).toBe('import');
    expect(s().imp.mode).toBe('existing');
    expect(s().imp.target).toBe('tx');
  });

  it('says what came of the rest: its state written into a copy of its RAW files, or just back', async () => {
    await triX();
    // The core's replies (its rules are halid-state's tests'), as the store words them.
    const call = backend().call.bind(backend());
    const reply = (wroteState: boolean) =>
      vi
        .spyOn(backend(), 'call')
        .mockImplementation(async (c) =>
          c.type === 'relinkScan' ? { type: 'relinked', scan: c.scan, others: [], wroteState } : call(c),
        );
    vi.spyOn(backend().platform, 'chooseFolder').mockResolvedValue('/Volumes/USB-COPY/trix-june');
    reply(true);
    await locate();
    expect(s().toastMsg).toBe(
      'Tri-X · Jun 2026 relinked — no saved state in the folder, but its 36 RAW files match this scan',
    );
    reply(false);
    await locate();
    expect(s().toastMsg).toBe('Tri-X · Jun 2026 is back online · /Volumes/USB-COPY/trix-june');
    vi.restoreAllMocks();
  });
});

describe('a drive plugged back in (FR-LIB-11)', () => {
  it('brings its scans back when the window gets focus again', async () => {
    await triX();
    const focus = async () => {
      act(() => void window.dispatchEvent(new Event('focus')));
      await settle();
    };
    // Still gone: nothing changes.
    await focus();
    expect(screen.getByText('DRIVE NOT CONNECTED')).toBeTruthy();
    plugIn(d().rolls.tx.scans[0].path);
    await focus();
    expect(screen.queryByText('DRIVE NOT CONNECTED')).toBeNull();
    // Gold 200 is on the same drive.
    expect(d().offline).toEqual({});
  });
});
