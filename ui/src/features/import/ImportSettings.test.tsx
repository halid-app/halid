// Importing a folder that already has Halid settings (FR-IMP-09), on the
// rendered app and the mock: CineStill's folder, its roll removed from the
// library first. The folder step says whose settings they are, and Continue
// asks what to do with them before anything changes: keep them, the roll
// coming back as it was, or start over, the folder imported as new.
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
const dialog = () => document.querySelector('[data-component="FolderSettingsDialog"]')?.textContent ?? '';

/** Through the remaining steps, without a flat-field, to the end of the import. */
async function importAsNew() {
  await act(async () => {
    s().impSet({ step: 'setup' });
    await s().changeImport({ flat: 'none' });
    await s().impNext();
  });
  await settle();
}

describe('a folder that has Halid settings', () => {
  it('says whose they are, and asks before importing: kept, the roll comes back as it was', async () => {
    await folderStep();
    expect(d().rolls.cs).toBeUndefined();
    expect(page()).toContain('This folder was imported before, as CineStill 400D · Sep 2026.');
    expect(s().overlay).toBeNull();
    await press('Enter');
    expect(s().overlay).toBe('importSettings');
    expect(s().imp.step).toBe('folder');
    expect(dialog()).toContain('This folder was imported before');
    expect(dialog()).toContain('Frames36');
    expect(dialog()).toContain('Scanned24 Sep 2026');
    expect(dialog()).toMatch(/Last saved\d+ Sep 2026 · \d\d:40/);
    expect(screen.getByRole('button', { name: /Keep its settings/ })).toBe(document.activeElement);
    await press('Enter');
    expect(s().overlay).toBeNull();
    expect(s().imp.step).toBe('progress');
    expect(s().imp.imported).toEqual({ roll: 'cs', scan: 'cs-1', adopted: true });
    expect(d().rolls.cs.scans.map((e) => e.id)).toEqual(['cs-1']);
    expect(d().imports['cs-1']).toMatchObject({ total: 36, read: 36 });
    await press('Enter');
    expect(s().screen).toBe('roll');
    expect(s().rowSel).toEqual({ scan: 'cs-1', variant: 'default' });
    expect(s().toastMsg).toBe('CineStill 400D · Sep 2026 is back, with its settings');
  });

  it('starts over: on through the steps, told before, the settings set aside and the folder imported as new', async () => {
    await folderStep();
    await press('Enter');
    await press('KeyS');
    expect(s().overlay).toBeNull();
    expect(s().imp).toMatchObject({ step: 'roll', settings: 'startOver' });
    act(() => s().impSet({ step: 'setup' }));
    expect(page()).toContain('this folder’s settings are moved aside to .halid.previous beside its RAW files');
    await importAsNew();
    const imported = s().imp.imported!;
    expect(imported.adopted).toBe(false);
    expect(imported.scan).not.toBe('cs-1');
    expect(d().rolls[imported.roll].scans.map((e) => e.id)).toEqual([imported.scan]);
  });

  it('closes the question when another folder comes, as one dropped on the window', async () => {
    await folderStep();
    await press('Enter');
    expect(s().overlay).toBe('importSettings');
    await act(() => s().dropFolder('/Users/eva/Scans/2026-09-22 ektar'));
    await settle();
    expect(s().overlay).toBeNull();
    expect(d().importFolder.listing?.settings).toBeNull();
  });

  it('changes nothing when the question is closed', async () => {
    await folderStep();
    await press('Enter');
    await press('Escape');
    expect(s().overlay).toBeNull();
    expect(s().imp).toMatchObject({ step: 'folder', settings: null, imported: null });
    expect(d().rolls.cs).toBeUndefined();
  });

  it('already in the library: says so, and opens its roll page', async () => {
    await folderStep({ removed: false });
    expect(page()).toContain('This folder is already in your library, as CineStill 400D · Sep 2026.');
    await press('Enter');
    expect(dialog()).toContain('Already in your library, as CineStill 400D · Sep 2026');
    await press('Enter');
    expect(s().overlay).toBeNull();
    expect(s().screen).toBe('roll');
    expect(s().rollId).toBe('cs');
  });

  it('already in the library: starts its frames over in a new variant, the others as they were', async () => {
    await folderStep({ removed: false });
    const before = d().rolls.cs.scans[0].summary!.variants.map((v) => v.id);
    await press('Enter');
    await press('KeyN');
    await settle();
    expect(s().screen).toBe('roll');
    const after = d().rolls.cs.scans[0].summary!.variants.map((v) => v.id);
    expect(after.slice(0, before.length)).toEqual(before);
    expect(after).toHaveLength(before.length + 1);
    expect(s().rowSel).toEqual({ scan: 'cs-1', variant: after.at(-1) });
  });

  it('damaged with no good copy: asks only to start over, the settings set aside', async () => {
    await folderStep({ damaged: true });
    expect(page()).toContain('scan.json is damaged, and has no good copy to come back from. Nothing was changed.');
    await press('Enter');
    expect(dialog()).toContain('.halid.damaged');
    expect(screen.queryByRole('button', { name: /Keep its settings/ })).toBeNull();
    await press('Enter');
    expect(s().imp).toMatchObject({ step: 'roll', settings: 'startOver' });
    await importAsNew();
    expect(s().imp.imported?.adopted).toBe(false);
  });
});
