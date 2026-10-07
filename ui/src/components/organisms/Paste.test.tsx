// Copy and paste between frames (FR-ROLL-01, -02) on the rendered app and
// the mock backend: the clipboard's keys copy and paste a frame's settings
// in Review and Edit, Ctrl ⇧ V chooses what, and text fields keep theirs.
import { act } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { d, frame, openEdit, press, s, settle } from '../../test/edit';

/** What the clipboard's keys do: the menu's Copy and Paste on macOS, Ctrl C and Ctrl V elsewhere. */
const clipboard = async (type: 'copy' | 'paste', on: Element = document.activeElement ?? document.body) => {
  const e = new Event(type, { bubbles: true, cancelable: true });
  act(() => void on.dispatchEvent(e));
  await settle();
  return e.defaultPrevented;
};
const dialog = () => document.querySelector('[data-component="PasteDialog"]')?.textContent ?? '';

describe('copy and paste', () => {
  it('copies frame 16 and pastes it onto 17, every group', async () => {
    await openEdit('Lab'); // CineStill 16: D+2 M−1
    expect(await clipboard('copy')).toBe(true);
    expect(s().toastMsg).toBe("Copied frame 16's settings · Ctrl V pastes · Ctrl ⇧V chooses what");
    expect(d().clipboard?.index).toBe(16);
    await press('ArrowRight');
    await clipboard('paste');
    expect(frame().edit.lab).toMatchObject({ d: 2, m: -1 });
    expect(s().toastMsg).toBe('Pasted to frame 17: Lab, levels, straighten, rotate, flip');
  });

  it('Ctrl ⇧ V shows what was copied and pastes only what is chosen, which Ctrl V then reuses', async () => {
    await openEdit('Lab');
    await clipboard('copy');
    await press('ArrowRight');
    await press('Ctrl+Shift+KeyV');
    expect(dialog()).toContain('Paste settings to frame 17');
    expect(dialog()).toContain('Copied from frame 16');
    expect(dialog()).toContain('Lab stepsD+2 C0 M−1 Y0 K0 S0');
    expect(dialog()).toContain('Straighten, rotate, flip+0.0° · 0° · flip off');
    expect(dialog()).toContain('NEVER PASTED');
    await press('Digit1'); // not the Lab steps
    await press('Enter');
    expect(s().overlay).toBeNull();
    expect(frame().edit.lab.d).toBe(0);
    expect(s().toastMsg).toBe('Pasted to frame 17: levels, straighten, rotate, flip');
    // Ctrl V takes the same choice.
    await press('ArrowRight');
    await clipboard('paste');
    expect(frame().edit.lab.d).toBe(0);
  });

  it('pastes nothing before a copy, and leaves text fields their own Copy and Paste', async () => {
    await openEdit('Lab');
    await clipboard('paste');
    expect(s().toastMsg).toBe('Nothing copied yet — Ctrl C copies the active frame’s settings');
    const input = document.createElement('input');
    document.body.append(input);
    input.focus();
    expect(await clipboard('copy', input)).toBe(false);
    expect(d().clipboard).toBeNull();
    input.remove();
  });

  it('Ctrl ⌫ resets every correction but the geometry', async () => {
    await openEdit('Lab');
    await press('Ctrl+Backspace');
    expect(frame().edit.lab).toMatchObject({ d: 0, m: 0 });
  });
});
