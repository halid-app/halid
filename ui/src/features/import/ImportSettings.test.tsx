// Importing a folder that already has Halid settings (#228), on the rendered
// app and the mock: CineStill's folder, its roll removed from the library
// first. The folder step says whose settings they are; they come back with
// the roll, or are set aside and the folder imported as new.
import { act, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { createMockBackend } from '../../backend/mock';
import { startSession } from '../../store/session';
import { d, press, s, settle } from '../../test/edit';

const FOLDER = '/Users/eva/Scans/2026-09 cinestill';

/** The import's folder step on CineStill's folder; with `removed`, its roll is out of the library first. */
async function folderStep({ removed = true, damaged = false } = {}) {
  await startSession(() => createMockBackend({ damaged }));
  render(<App />);
  await settle();
  if (removed) {
    s().openRoll('cs');
    await act(() => s().removeCur());
  }
  await act(async () => {
    s().goImport();
    await s().readFolder(FOLDER);
  });
  await settle();
}

const page = () => document.body.textContent ?? '';

describe('a folder that has Halid settings', () => {
  it('says whose they are, and imports with them: the roll comes back as it was', async () => {
    await folderStep();
    expect(d().rolls.cs).toBeUndefined();
    expect(page()).toContain('HALID SETTINGS · CINESTILL 400D · SEP 2026 · 36 FRAMES · SCANNED 24 SEP 2026');
    expect(s().imp.existing).toBe('keep');
    expect(screen.getByRole('button', { name: /Import with its settings/ })).toBeTruthy();
    await press('Enter');
    expect(s().imp.step).toBe('progress');
    expect(s().imp.imported).toEqual({ roll: 'cs', scan: 'cs-1', adopted: true });
    expect(d().rolls.cs.scans.map((e) => e.id)).toEqual(['cs-1']);
    expect(d().imports['cs-1']).toMatchObject({ total: 36, read: 36 });
    await press('Enter');
    expect(s().screen).toBe('roll');
    expect(s().rowSel).toEqual({ scan: 'cs-1', variant: 'default' });
    expect(s().toastMsg).toBe('CineStill 400D · Sep 2026 is back, with its settings');
  });

  it('starts over: the settings set aside, the folder imported as new through the steps', async () => {
    await folderStep();
    await press('KeyJ');
    expect(s().imp.existing).toBe('startOver');
    expect(screen.getByRole('button', { name: /^Continue/ })).toBeTruthy();
    await press('Enter');
    expect(s().imp.step).toBe('roll');
    await act(async () => {
      s().impSet({ step: 'setup', flat: 'none' });
      await s().impNext();
    });
    await settle();
    const imported = s().imp.imported!;
    expect(imported.adopted).toBe(false);
    expect(imported.scan).not.toBe('cs-1');
    expect(d().rolls[imported.roll].scans.map((e) => e.id)).toEqual([imported.scan]);
  });

  it('already in the library: says so, and goes to its roll page', async () => {
    await folderStep({ removed: false });
    expect(page()).toContain('This folder is already in your library, as CineStill 400D · Sep 2026.');
    await press('Enter');
    expect(s().imp.step).toBe('folder');
    screen.getByRole('button', { name: 'Go to its roll page' }).click();
    await settle();
    expect(s().screen).toBe('roll');
    expect(s().rollId).toBe('cs');
  });

  it('damaged with no good copy: imports only as new, the settings set aside', async () => {
    await folderStep({ damaged: true });
    expect(page()).toContain('scan.json is damaged, and has no good copy to come back from. Nothing was changed.');
    expect(page()).toContain('.halid.damaged');
    await press('Enter');
    expect(s().imp.step).toBe('roll');
    await act(async () => {
      s().impSet({ step: 'setup', flat: 'none' });
      await s().impNext();
    });
    await settle();
    expect(s().imp.imported?.adopted).toBe(false);
  });
});
