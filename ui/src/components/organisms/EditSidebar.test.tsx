// Edit's sidebar, its samplers and the Preferences sheet by keyboard alone
// (NFR-KEY-01; FR-KEY-05, -07): the real app on the mock backend (the real
// core, as WebAssembly), keys pressed on whatever has focus, as a browser
// sends them.
import { act, render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { backend } from '../../backend';
import { runCommand } from '../../commands';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';

const s = () => useApp.getState();
const d = () => useData.getState();
const frame = () => d().frames[d().open!.frameIds[s().active]];
const variant = () => d().open!.variant;
const focused = () => document.activeElement?.closest('[data-ctl]')?.getAttribute('data-ctl') ?? null;

const KEYS: Record<string, string> = {
  Enter: 'Enter',
  Space: ' ',
  Escape: 'Escape',
  Backspace: 'Backspace',
  Tab: 'Tab',
  ArrowUp: 'ArrowUp',
  ArrowDown: 'ArrowDown',
  ArrowLeft: 'ArrowLeft',
  ArrowRight: 'ArrowRight',
  Equal: '=',
  Comma: ',',
  BracketRight: ']',
};

/** Until the backend is idle and the UI has applied what came back. */
const settle = () =>
  act(async () => {
    await backend().idle();
    await new Promise((r) => setTimeout(r, 0));
  });

/** Press "KeyW", "Shift+ArrowUp", "Ctrl+Comma" … on the focused element. */
async function press(combo: string) {
  const parts = combo.split('+');
  const code = parts.pop()!;
  const letter = /^Key([A-Z])$/.exec(code)?.[1];
  const digit = /^Digit(\d)$/.exec(code)?.[1];
  const shift = parts.includes('Shift');
  const key = letter ? (shift ? letter : letter.toLowerCase()) : (digit ?? KEYS[code] ?? code);
  const init = {
    key,
    code,
    shiftKey: shift,
    ctrlKey: parts.includes('Ctrl'),
    altKey: parts.includes('Alt'),
    bubbles: true,
    cancelable: true,
  };
  const target = document.activeElement ?? document.body;
  await act(async () => {
    target.dispatchEvent(new KeyboardEvent('keydown', init));
    target.dispatchEvent(new KeyboardEvent('keyup', init));
  });
  await settle();
}

/** CineStill frame 16 (CORRECTED D+2 M−1) in Edit, on a tab. */
async function openEdit(tab?: string) {
  await s().openScan('cs', 15);
  useApp.setState({ screen: 'detail' });
  render(<App />);
  await settle();
  if (tab) await press(`Digit${['Lab', 'Base', 'Levels', 'Frame', 'Export'].indexOf(tab) + 1}`);
}

/** Tab from the image to a control of the tab on show. */
async function focusControl(id: string) {
  await press('Tab');
  for (let i = 0; i < 12 && focused() !== id; i++) await press('Tab');
  expect(focused()).toBe(id);
}

describe('the sidebar’s controls', () => {
  it('Tab goes from the image into them; ↑ ↓ adjust, ⇧ for coarse steps, ⌫ resets', async () => {
    await openEdit('Levels');
    await press('Tab');
    expect(focused()).toBe('levels');
    await press('Tab');
    expect(focused()).toBe('clipLow');
    await press('ArrowUp');
    expect(variant().controls.clipLow).toBeCloseTo(0.15);
    await press('Shift+ArrowUp');
    expect(variant().controls.clipLow).toBeCloseTo(0.65);
    await press('ArrowDown');
    expect(variant().levels.clipLow).toBeCloseTo(0.006);
    await press('Backspace');
    expect(variant().controls.clipLow).toBeCloseTo(0.1);
    // ⇧Tab goes back; Tab goes round.
    await press('Shift+Tab');
    expect(focused()).toBe('levels');
  });

  it('↵ and Space pick the next option and ⇧↵ the previous: Lock takes the levels in use', async () => {
    await openEdit('Levels');
    const inUse = frame().stats!.levels;
    await focusControl('levels');
    await press('Enter');
    expect(frame().edit.levels).toEqual(inUse);
    expect(document.querySelector('[data-component="TabDiff"]')?.textContent).toBe('LV Locked');
    await press('Shift+Enter');
    expect(frame().edit.levels).toBeNull();
    await press('Space');
    expect(frame().edit.levels).toEqual(inUse);
  });

  it('fine-tune: on, the linked points move together, off puts them back', async () => {
    await openEdit('Levels');
    await focusControl('fineTune');
    await press('Space');
    await press('Tab');
    expect(focused()).toBe('fineTuneLinked');
    await press('Tab');
    expect(focused()).toBe('blackR');
    for (let i = 0; i < 3; i++) await press('ArrowUp');
    expect(frame().edit.fineTune.black.map((v) => v.toFixed(2))).toEqual(['0.03', '0.03', '0.03']);
    // The points the render drew moved with them.
    expect(frame().stats!.points!.lo[0]).toBeCloseTo(frame().stats!.levels!.lo[0] + 0.03);
    // Separate: one channel at a time.
    await press('Shift+Tab');
    await press('Enter');
    expect(frame().edit.fineTune.linked).toBe(false);
    await focusControl('whiteG');
    await press('ArrowDown');
    expect(frame().edit.fineTune.white.map((v) => v.toFixed(2))).toEqual(['0.00', '-0.01', '0.00']);
    await focusControl('fineTune');
    await press('Space');
    expect(frame().edit.fineTune).toMatchObject({ black: [0, 0, 0], white: [0, 0, 0] });
  });

  it('↵ on a slider types a value: ↵ uses it, Esc goes back', async () => {
    await openEdit('Levels');
    await focusControl('clipHigh');
    await press('Enter');
    const input = document.activeElement as HTMLInputElement;
    expect(input.dataset.ctlInput).toBe('clipHigh');
    input.value = '1.25%';
    await press('Enter');
    expect(variant().controls.clipHigh).toBeCloseTo(1.25);
    expect(focused()).toBe('clipHigh');
    await press('Enter');
    (document.activeElement as HTMLInputElement).value = '3';
    await press('Escape');
    expect(variant().controls.clipHigh).toBeCloseTo(1.25);
    expect(focused()).toBe('clipHigh');
  });

  it('the correction keys do nothing while a control has focus; Esc goes back to the image', async () => {
    await openEdit('Levels');
    await focusControl('levels');
    await press('KeyW');
    expect(frame().edit.lab.d).toBe(2);
    await press('Escape');
    expect(focused()).toBeNull();
    await press('KeyW');
    expect(frame().edit.lab.d).toBe(3);
  });

  it('[ ] rotate and H flips the frame, as its settings', async () => {
    await openEdit();
    await press('BracketRight');
    expect(frame().controls.rotate).toBe('90');
    await press('KeyH');
    expect(frame().controls.flip).toBe(true);
    await press('Ctrl+KeyZ');
    expect(frame().controls.flip).toBe(false);
  });

  it('Ctrl B hides the sidebar, and remembers it', async () => {
    await openEdit();
    await press('Ctrl+KeyB');
    expect(document.querySelector('[data-component="EditSidebar"]')).toBeNull();
    expect(localStorage.getItem('fc.sbHidden')).toBe('1');
    await press('Ctrl+KeyB');
    expect(document.querySelector('[data-component="EditSidebar"]')).not.toBeNull();
  });
});

describe('the samplers', () => {
  it('Manual starts the base eyedropper; ↵ uses the rebate under the rectangle, for every frame', async () => {
    await openEdit('Base');
    await focusControl('baseMode');
    await press('ArrowUp');
    expect(s().sampling).toMatchObject({ kind: 'base', negative: true });
    expect(document.querySelector('[data-component="CaptureView"]')).not.toBeNull();
    // It starts by the capture's edge: on the mock's holder.
    expect(s().sampling!.probe).toMatchObject({ on: 'holder' });
    await press('Enter');
    expect(s().toastMsg).toMatch(/sample the unexposed film edge/);
    expect(variant().base.mode).toBe('auto');
    // Down onto the rebate, ten steps at a time; N and Ctrl = change the view.
    await press('Shift+ArrowDown');
    expect(s().sampling!.probe).toMatchObject({ on: 'rebate' });
    await press('KeyN');
    expect(s().sampling!.negative).toBe(false);
    await press('Ctrl+Equal');
    expect(s().sampling!.zoom).toBe(2);
    await press('Alt+ArrowRight');
    expect(s().sampling!.region.w).toBeCloseTo(0.085);
    await press('Enter');
    expect(s().sampling).toBeNull();
    expect(variant().base).toMatchObject({ mode: 'manual', frame: 16 });
    expect(s().toastMsg).toBe('Film base from frame 16’s rebate, for every frame');
  });

  it('Esc, or another tab, cancels a sampler', async () => {
    await openEdit('Base');
    await focusControl('baseMode');
    await press('ArrowUp');
    await press('Escape');
    expect(s().sampling).toBeNull();
    runCommand('edit.sampleBase');
    expect(s().sampling).not.toBeNull();
    await press('Digit1');
    expect(s().sampling).toBeNull();
  });

  it('Pick neutral shows the steps it would set, and ↵ sets them', async () => {
    await openEdit();
    s().openPalette();
    s().setPaletteQuery('pick neutral');
    runCommand('palette.run');
    await settle();
    expect(s().sampling).toMatchObject({ kind: 'neutral' });
    const probe = s().sampling!.probe;
    expect(probe).toMatchObject({ kind: 'neutral' });
    await press('ArrowLeft');
    await press('Enter');
    expect(s().sampling).toBeNull();
    expect(s().toastMsg).toMatch(/^Neutral picked: C[+−0]/);
    const { c, m, y } = frame().steps;
    expect({ c, m, y }).toEqual(probe?.kind === 'neutral' && { c: probe.steps.c, m: probe.steps.m, y: probe.steps.y });
  });
});

describe('the Preferences sheet', () => {
  it('Ctrl , opens it on its first control, with the same keys; Esc closes it', async () => {
    await openEdit();
    await press('Ctrl+Comma');
    expect(s().overlay).toBe('prefs');
    expect(focused()).toBe('keyPreset');
    await press('ArrowDown');
    expect(d().preferences!.keys).toBe('numpad');
    await focusControl('stepDensity');
    await press('ArrowUp');
    expect(d().preferences!.lab.stepDensity).toBeCloseTo(0.055);
    await press('Backspace');
    expect(d().preferences!.lab.stepDensity).toBeCloseTo(0.05);
    await press('Escape');
    expect(s().overlay).toBeNull();
  });
});
