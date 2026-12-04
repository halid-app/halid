// Importing a folder that already has Halid settings (FR-IMP-09), on the rendered app and the mock: CineStill's.
import { act, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { App } from '../../App';
import { backend } from '../../backend';
import { createMockBackend } from '../../backend/mock';
import { useData } from '../../store/data';
import { startSession } from '../../store/session';
import { d, press, s, settle } from '../../test/edit';

const FOLDER = '/Users/eva/Scans/2026-09 cinestill';

/** The app on the library; with `removed`, CineStill's roll is out of it, its folder keeping its settings. */
async function library({ removed = true, damaged = false } = {}) {
  await startSession(() => createMockBackend({ damaged }));
  render(<App />);
  await settle();
  if (removed) {
    await act(() => s().removeRoll('cs'));
  }
}

/** The import's folder step on CineStill's folder, reached as ← → reach it: not chosen on purpose. */
async function folderStep(opts: { removed?: boolean; damaged?: boolean } = {}) {
  await library(opts);
  await act(async () => {
    s().goImport();
    await s().readFolder(FOLDER);
  });
  await settle();
}

/** CineStill's folder chosen with the picker, as `F` opens it. */
async function chosen(opts: { removed?: boolean } = {}) {
  await library(opts);
  act(() => s().goImport());
  vi.spyOn(backend().platform, 'chooseFolder').mockResolvedValueOnce(FOLDER);
  await press('KeyF');
  await settle();
}

const page = () => document.body.textContent ?? '';
const dialog = () => document.querySelector('[data-component="FolderSettingsDialog"]')?.textContent ?? '';
const wayUp = () => screen.queryByRole('radiogroup', { name: 'Which way up' });
const hints = () => document.querySelector('[data-component="KeyHintLine"]')?.textContent ?? '';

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

  it('starts over: back on the folder step as a new folder, told before, the settings set aside and the folder imported as new', async () => {
    await folderStep();
    expect(wayUp()).toBeNull();
    await press('Enter');
    await press('KeyS');
    expect(s().overlay).toBeNull();
    expect(s().imp).toMatchObject({ step: 'folder', settings: 'startOver' });
    expect(page()).toContain('STARTING OVER');
    expect(page()).not.toContain('Continue asks whether');
    // A new scan's question, now it's one: which way up the roll went in (FR-GEO-12).
    expect(wayUp()).not.toBeNull();
    expect(hints()).toContain('upside down');
    await press('KeyT');
    expect(s().imp.upsideDown).toBe(true);
    // Answered once: Continue goes on, a repeat roll's import from this step (FR-IMP-11).
    await press('Enter');
    expect(s().overlay).toBeNull();
    expect(s().imp.step).toBe('progress');
    expect(s().imp.imported?.adopted).toBe(false);
  });

  it('starts over through the steps, told on the last before the import starts', async () => {
    await folderStep();
    await press('Enter');
    await press('KeyS');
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
    expect(s().imp).toMatchObject({ step: 'folder', settings: 'startOver' });
    await importAsNew();
    expect(s().imp.imported?.adopted).toBe(false);
  });

  it('leads the folder step, Which way up left out and T doing nothing until a new scan is made', async () => {
    await folderStep();
    const step = document.querySelector('[data-component="ImportConsole"]')!;
    const notices = [...step.querySelectorAll('[data-component="Notice"]')];
    expect(notices[0]?.textContent).toContain('HALID SETTINGS');
    expect(wayUp()).toBeNull();
    expect(hints()).not.toContain('upside down');
    await press('KeyT');
    expect(s().imp.upsideDown).toBe(false);
    expect(s().overlay).toBeNull();
  });
});

describe('a folder with settings chosen on purpose (FR-IMP-09)', () => {
  it('asks at once when chosen with the picker; Esc leaves the notice, and Continue asks again', async () => {
    await chosen();
    expect(s().overlay).toBe('importSettings');
    expect(dialog()).toContain('This folder was imported before');
    await press('Escape');
    expect(s().overlay).toBeNull();
    expect(s().imp).toMatchObject({ step: 'folder', settings: null });
    expect(page()).toContain('This folder was imported before, as CineStill 400D · Sep 2026.');
    await press('Enter');
    expect(s().overlay).toBe('importSettings');
  });

  it('asks at once when dropped on the window', async () => {
    await library();
    await act(() => s().dropFolder(FOLDER));
    await settle();
    expect(s().screen).toBe('import');
    expect(s().overlay).toBe('importSettings');
  });

  it('reached with ← →, only says so: Continue asks', async () => {
    await chosen();
    await press('Escape');
    await press('ArrowRight');
    await settle();
    expect(d().importFolder.listing?.path).not.toBe(FOLDER);
    await press('ArrowLeft');
    await settle();
    expect(d().importFolder.listing?.path).toBe(FOLDER);
    expect(s().overlay).toBeNull();
    expect(page()).toContain('This folder was imported before');
    await press('Enter');
    expect(s().overlay).toBe('importSettings');
  });

  it('already in the library: asks at once too', async () => {
    await chosen({ removed: false });
    expect(dialog()).toContain('Already in your library, as CineStill 400D · Sep 2026');
  });

  it('saved by a newer version: nothing to ask, so no question, and Continue stays off', async () => {
    await folderStep();
    const l = d().importFolder.listing!;
    act(() => s().impSet({ askWhenRead: l.path }));
    act(() =>
      useData.setState({
        importFolder: {
          ...d().importFolder,
          listing: {
            ...l,
            settings: { type: 'blocked', problem: { type: 'newer', file: 'scan.json', found: 9, supported: 8 } },
            answers: [],
          },
        },
      }),
    );
    expect(s().overlay).toBeNull();
    expect(wayUp()).toBeNull();
    await press('Enter');
    expect(s().overlay).toBeNull();
    expect(s().imp.step).toBe('folder');
  });
});
