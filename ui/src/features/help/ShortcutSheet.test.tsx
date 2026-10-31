// The shortcut sheet (`?`, FR-KEY-03) on the rendered app and the mock
// backend: where it's opened, that place's keys come first; it goes back to
// the dialog it covered; and it can be searched.
import { act, fireEvent, render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { openEdit, press, s, settle } from '../../test/edit';

const groups = (part: 'here' | 'others') =>
  [...document.querySelectorAll(`[data-component="ShortcutSheet"] [data-part="${part}"] [data-group]`)].map((g) =>
    g.getAttribute('data-group'),
  );

async function review() {
  await s().openScan('cs', 15);
  render(<App />);
  await settle();
}

describe('the shortcut sheet', () => {
  it('in Review, shows moving and accepting first', async () => {
    await review();
    await press('Shift+Slash');
    expect(s().overlay).toBe('keys');
    expect(groups('here')).toContain('ACCEPT & MOVE');
    expect(groups('here')).not.toContain('CROP MODE');
    expect(groups('others')).toContain('CROP MODE');
  });

  it('in crop mode, shows the mode’s keys first', async () => {
    await openEdit();
    await press('KeyC');
    expect(s().mode?.kind).toBe('crop');
    await press('Shift+Slash');
    expect(groups('here')[0]).toBe('CROP MODE');
  });

  it('in the library, shows the library’s keys', async () => {
    render(<App />);
    await settle();
    await press('Shift+Slash');
    expect(groups('here')).toContain('LIBRARY · ROLL · IMPORT · REVIEW');
    expect(groups('here')).not.toContain('ACCEPT & MOVE');
  });

  it('over a dialog, shows its keys first, and Esc goes back to it', async () => {
    await review();
    await press('Ctrl+KeyE');
    expect(s().overlay).toBe('export');
    await press('Shift+Slash');
    expect(groups('here')[0]).toBe('EXPORT');
    await press('Escape');
    expect(s().overlay).toBe('export');
  });

  it('is searched from / by action or by key; Esc leaves the search, then the sheet', async () => {
    await review();
    await press('Shift+Slash');
    await press('Slash');
    const field = document.activeElement as HTMLInputElement;
    expect(field.getAttribute('aria-label')).toBe('Search the shortcuts');
    act(() => {
      fireEvent.change(field, { target: { value: 'surround' } });
    });
    const rows = [
      ...document.querySelectorAll('[data-component="ShortcutSheet"] [data-group] .whitespace-pre-wrap'),
    ].map((r) => r.textContent);
    expect(rows).toEqual(['Cycle surround (review and edit, each remembered)']);
    await press('Escape');
    expect(s().overlay).toBe('keys');
    await press('Escape');
    expect(s().overlay).toBe(null);
  });
});
