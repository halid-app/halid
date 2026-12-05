// The UI scale from the palette (NFR-ACC-01): steps of the Preferences setting, stopping at its ends.
import { act, render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../App';
import { recorded } from '../backend/mock';
import { keyLabel } from '../keys/describe';
import { d, openEdit, s, settle } from '../test/edit';
import { isEnabled, runCommand } from './index';
import { filterPalette, paletteContext, paletteItems } from './palette';

const found = (q: string) => filterPalette(paletteItems(paletteContext(s(), d())), q, s().screen).map((i) => i.command);
const run = async (id: 'prefs.scaleUp' | 'prefs.scaleDown' | 'prefs.scaleReset') => {
  await act(async () => void runCommand(id));
  await settle();
};
const prefs = () => `Preferences ${keyLabel('prefs.open')}`;

describe('the UI scale from the palette', () => {
  it('is listed with nothing typed and found by zoom, on the library and in Edit', async () => {
    render(<App />);
    await settle();
    expect(found('')).toContain('prefs.scaleUp');
    expect(found('zoom')).toEqual(['prefs.scaleUp']);
    await openEdit();
    // Beside the picture's own zoom.
    expect(found('zoom in')).toEqual(expect.arrayContaining(['view.zoomIn', 'prefs.scaleUp']));
  });

  it('steps by 25 to 200%, says each, and the end isn’t offered', async () => {
    recorded.scales.length = 0;
    for (let i = 0; i < 4; i++) await run('prefs.scaleUp');
    expect(recorded.scales).toEqual([1.25, 1.5, 1.75, 2]);
    expect(d().preferences?.uiScale).toBe(200);
    expect(s().toastMsg).toBe(`UI scale 200% · 100% in ${prefs()}`);
    expect(isEnabled('prefs.scaleUp')).toBe(false);
    expect(found('zoom')).toEqual(['prefs.scaleDown', 'prefs.scaleReset']);
  });

  it('steps down to 100%, and comes back to it at once', async () => {
    await run('prefs.scaleUp');
    await run('prefs.scaleDown');
    expect(d().preferences?.uiScale).toBe(100);
    expect(s().toastMsg).toBe(`UI scale 100% · in ${prefs()}`);
    expect([isEnabled('prefs.scaleDown'), isEnabled('prefs.scaleReset')]).toEqual([false, false]);
    await run('prefs.scaleUp');
    await run('prefs.scaleUp');
    await run('prefs.scaleReset');
    expect(d().preferences?.uiScale).toBe(100);
  });

  it('is Preferences’ UI scale', async () => {
    render(<App />);
    await settle();
    await run('prefs.scaleUp');
    act(() => s().openOverlay('prefs'));
    await settle();
    const row = document.querySelector('[data-ctl="uiScale"]');
    expect(row?.querySelector('[aria-pressed="true"]')?.textContent).toBe('125%');
  });
});
