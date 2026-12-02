// Keys (FR-KEY-06) on the rendered app and the mock backend.
import { act, fireEvent, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { d, openEdit, press, s, settle } from '../../test/edit';

const chosen = () => document.querySelector('[data-component="KeyRow"][aria-current="true"]');
const CROP_ON_SHIFT_G = { preset: 'letters', scope: 'edit', command: 'edit.crop', keys: ['Shift+G'] };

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
  fireEvent.change(document.activeElement!, { target: { value: 'crop mode' } });
  await settle();
  expect(chosen()?.getAttribute('data-command')).toBe('edit.crop');
}

/** Preferences' keys: each step's caps, + then −, with what their tips say they do to the picture. */
const deck = () =>
  [...document.querySelectorAll('[data-component="KeyDeck"] [data-component="KeyColumn"]')].map((col) =>
    [...col.querySelectorAll('[data-component="StepKey"]')].map(
      (cap) => `${cap.textContent} ${cap.getAttribute('title')?.split(' · ')[1]}`,
    ),
  );

describe('Preferences’ keys (FR-KEY-02, FR-LAB-05)', () => {
  it('shows each + key over its − key, its tip saying what it does, turned round with the sign', async () => {
    await openEdit();
    await press('Ctrl+Comma');
    expect(deck()[0]).toEqual(['+W darker', '−S lighter']);
    expect(deck()[3]).toEqual(['+U more cyan', '−J more red']);
    await act(() => s().setPreference('invertDensity', { type: 'set', value: true }));
    await settle();
    expect(deck()[0]).toEqual(['+W lighter', '−S darker']);
    // Contrast has no sign: it stays as it was.
    expect(deck()[1]).toEqual(['+E more contrast', '−D less contrast']);
  });

  it('marks a key that’s the user’s, not the preset’s', async () => {
    await openEdit();
    await press('Ctrl+Comma');
    await click('Change keys…');
    await press('Slash');
    fireEvent.change(document.activeElement!, { target: { value: 'density' } });
    await settle();
    await press('Enter');
    await press('KeyT');
    await press('Escape');
    await press('Escape');
    expect(s().overlay).toBe('prefs');
    const plus = document.querySelector('[data-component="KeyColumn"] [data-component="StepKey"]');
    expect(plus?.textContent).toBe('+T');
    expect(plus?.querySelector('.text-accent')?.textContent).toBe('T');
  });
});

describe('Keys', () => {
  it('changes crop mode’s key: the new one works at once, the old one is free', async () => {
    await cropInKeys();
    await press('Enter');
    expect(s().remap?.capturing).toBe(true);
    await press('Shift+KeyG');
    expect(d().keymap).toEqual([CROP_ON_SHIFT_G]);
    expect(chosen()?.textContent).toContain('was');
    // Esc leaves the search, then goes back to Preferences, then closes it.
    for (const back of ['keymap', 'prefs', null]) {
      await press('Escape');
      expect(s().overlay).toBe(back);
      if (back === 'prefs') expect(screen.getByText('1 changed from the preset')).toBeTruthy();
      if (back === 'prefs') expect(document.querySelector('[data-component="KeyDeck"] .text-accent')).toBeNull();
    }
    await press('KeyC');
    expect(s().mode).toBeNull();
    await press('Shift+KeyG');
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
    await press('Shift+KeyG');
    expect(d().keymap).toEqual([]);
    await press('Escape');
    expect(s().overlay).toBeNull();
  });

  it('is on the shortcut sheet as changed', async () => {
    await cropInKeys();
    await press('Enter');
    await press('Shift+KeyG');
    await press('Escape');
    await press('Shift+Slash');
    const row = [...document.querySelectorAll('[data-component="ShortcutSheet"] [data-group] > div')].find((r) =>
      r.textContent?.endsWith('Crop mode'),
    );
    expect(row?.textContent).toBe('⇧GCrop mode');
  });

  it('goes back to the preset: one action with ⌫, all of them after asking, or from an exported key map', async () => {
    await cropInKeys();
    await press('Enter');
    await press('Shift+KeyG');
    await click('Export…');
    expect(s().toastMsg).toBe('Key map exported to halid keys.json');
    // All of them asks first, saying how many go; Esc keeps them.
    await click('All back to the preset…');
    expect(s().overlay).toBe('replaceKeys');
    const asked = () => document.querySelector('[data-component="ReplaceKeysDialog"]')?.textContent;
    expect(asked()).toContain('Put every key back to the Letters preset?');
    expect(asked()).toContain('Your 1 change goes back to the Letters preset’s keys.');
    await press('Escape');
    expect([s().overlay, d().keymap]).toEqual(['keymap', [CROP_ON_SHIFT_G]]);
    await click('All back to the preset…');
    await press('Enter');
    expect([s().overlay, d().keymap]).toEqual(['keymap', []]);
    expect(s().toastMsg).toBe('Every key back to the Letters preset’s');
    // An import with nothing to lose doesn't ask.
    await click('Import…');
    expect(d().keymap).toEqual([CROP_ON_SHIFT_G]);
    expect(s().toastMsg).toBe('Key map imported: 1 change');
    // With changes to lose, it says that it replaces them.
    await click('Import…');
    expect(s().overlay).toBe('replaceKeys');
    expect(asked()).toContain('Replace your key changes with halid keys.json’s?');
    expect(asked()).toContain('your 1 change goes, and the file’s 1 change comes in');
    fireEvent.click(screen.getByRole('button', { name: /^Replace 1 change/ }));
    await settle();
    expect([s().overlay, d().keymap]).toEqual(['keymap', [CROP_ON_SHIFT_G]]);
    // Back in Keys, out of the search: ⌫ is the list's.
    await press('Backspace');
    expect(d().keymap).toEqual([]);
  });
});
