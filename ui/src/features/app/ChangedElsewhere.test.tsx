// A scan saved on another computer while it's open here (FR-DATA-09), on the rendered app and the mock backend.
import { act, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { changeElsewhere } from '../../backend/mock';
import { frame, openEdit, press, s, settle } from '../../test/edit';

const CINESTILL = '/Users/eva/Scans/2026-09 cinestill';
const dialog = () => document.querySelector('[data-component="ChangedElsewhereDialog"]')?.textContent ?? '';
const focusWindow = async () => {
  await act(async () => void window.dispatchEvent(new Event('focus')));
  await settle();
};

/** Frame 1 of CineStill open, saved meanwhile on another computer three steps darker; its density before. */
async function savedElsewhere() {
  await openEdit('Lab', 0);
  const before = frame().edit.lab.d;
  changeElsewhere(CINESTILL);
  return before;
}

describe('a scan saved on another computer', () => {
  it('with nothing to save, shows that version once back in the window', async () => {
    const before = await savedElsewhere();
    await focusWindow();
    expect(frame().edit.lab.d).toBe(before + 3);
    expect(s().status).toBe(
      'CineStill 400D · Sep 2026 · Scan 1 was saved on another computer: you’re seeing that version now',
    );
  });

  it('with a change to save, asks, and Take theirs (↵) shows theirs', async () => {
    const before = await savedElsewhere();
    await press('KeyW');
    expect(s().overlay).toBe('changedElsewhere');
    expect(dialog()).toContain('CineStill 400D · Sep 2026 · Scan 1 was saved on another computer');
    expect(frame().edit.lab.d).toBe(before + 1);
    await press('Enter');
    expect(s().overlay).toBeNull();
    expect(frame().edit.lab.d).toBe(before + 3);
  });

  it('Keep mine writes over theirs; Esc leaves the question for the next focus', async () => {
    const before = await savedElsewhere();
    await press('KeyW');
    await press('Escape');
    expect(s().overlay).toBeNull();
    await focusWindow();
    expect(s().overlay).toBe('changedElsewhere');
    expect(screen.getByRole('button', { name: /Keep mine, over theirs/ }).textContent).toContain('K');
    await press('KeyK');
    expect(s().overlay).toBeNull();
    expect(frame().edit.lab.d).toBe(before + 1);
    // What it wrote is what the next look finds: nothing to read again.
    await focusWindow();
    expect(frame().edit.lab.d).toBe(before + 1);
    expect(s().status ?? '').not.toContain('saved on another computer');
  });
});
