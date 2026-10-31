// Keys (FR-KEY-06) on the rendered app and the mock backend: an action's key
// changed from Preferences works at once, everywhere the key map is read; a
// key that's taken is refused, naming what has it; and the preset's keys
// come back, one action or all, or from a key map exported and imported.
import { fireEvent, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { d, openEdit, press, s, settle } from '../../test/edit';

const chosen = () => document.querySelector('[data-component="KeyRow"][aria-current="true"]');
const CROP_ON_SHIFT_C = { preset: 'letters', scope: 'edit', command: 'edit.crop', keys: ['Shift+C'] };

const click = async (name: string) => {
  fireEvent.click(screen.getByRole('button', { name }));
  await settle();
};

/** From Edit: Preferences, its Keys, and crop mode found by searching. */
async function cropInKeys() {
  await openEdit();
  await press('Ctrl+Comma');
  expect(s().overlay).toBe('prefs');
  await click('Change keys…');
  expect(s().overlay).toBe('keymap');
  await press('Slash');
  fireEvent.change(document.activeElement!, { target: { value: 'crop' } });
  await settle();
  expect(chosen()?.getAttribute('data-command')).toBe('edit.crop');
}

describe('Keys', () => {
  it('changes crop mode’s key: the new one works at once, the old one is free', async () => {
    await cropInKeys();
    await press('Enter');
    expect(s().remap?.capturing).toBe(true);
    await press('Shift+KeyC');
    expect(d().keymap).toEqual([CROP_ON_SHIFT_C]);
    expect(chosen()?.textContent).toContain('was');
    // Esc leaves the search, then goes back to Preferences, then closes it.
    for (const back of ['keymap', 'prefs', null]) {
      await press('Escape');
      expect(s().overlay).toBe(back);
      if (back === 'prefs') expect(screen.getByText('1 changed from the preset')).toBeTruthy();
    }
    await press('KeyC');
    expect(s().mode).toBeNull();
    await press('Shift+KeyC');
    expect(s().mode?.kind).toBe('crop');
  });

  it('refuses a key that’s taken, saying what has it; Esc stops waiting', async () => {
    await cropInKeys();
    await press('Enter');
    await press('KeyW');
    expect(d().keymap).toEqual([]);
    expect(document.querySelector('[data-part="refused"]')?.textContent).toMatch(/^W is taken: .+ \(Edit\)$/);
    await press('Enter');
    await press('Escape');
    expect(s().remap?.capturing).toBe(false);
    expect(s().overlay).toBe('keymap');
    expect(d().keymap).toEqual([]);
  });

  it('stops waiting for a key when closed or another row is clicked', async () => {
    await cropInKeys();
    await press('Enter');
    await click('Close Esc');
    expect(s().overlay).toBe('prefs');
    // A free key goes to Preferences, not to crop mode.
    await press('Shift+KeyC');
    expect(d().keymap).toEqual([]);
    await press('Escape');
    expect(s().overlay).toBeNull();
  });

  it('is on the shortcut sheet as changed', async () => {
    await cropInKeys();
    await press('Enter');
    await press('Shift+KeyC');
    await press('Escape');
    await press('Shift+Slash');
    const row = [...document.querySelectorAll('[data-component="ShortcutSheet"] [data-group] > div')].find((r) =>
      r.textContent?.endsWith('Crop mode'),
    );
    expect(row?.textContent).toBe('⇧CCrop mode');
  });

  it('goes back to the preset: one action with ⌫, all of them, or from an exported key map', async () => {
    await cropInKeys();
    await press('Enter');
    await press('Shift+KeyC');
    await click('Export…');
    expect(s().toastMsg).toBe('Key map exported to halid keys.json');
    await click('All back to the preset');
    expect(d().keymap).toEqual([]);
    await click('Import…');
    expect(d().keymap).toEqual([CROP_ON_SHIFT_C]);
    expect(s().toastMsg).toBe('Key map imported: 1 change');
    // Out of the search, ⌫ is the list's.
    await press('Escape');
    await press('Backspace');
    expect(d().keymap).toEqual([]);
  });
});
