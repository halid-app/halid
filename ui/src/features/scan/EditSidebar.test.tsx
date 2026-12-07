// Edit's sidebar, its samplers and the Preferences sheet by keyboard alone (NFR-KEY-01; FR-KEY-05, -07).
import { act } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { backend } from '../../backend';
import { recorded } from '../../backend/mock';
import { runCommand } from '../../commands';
import { visiblePalette } from '../../commands/palette';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import type { SamplingMode } from '../../store/mode';
import {
  d,
  focusControl,
  focused,
  focusOn,
  frame,
  holdClock,
  openEdit,
  press,
  s,
  settle,
  variant,
} from '../../test/edit';

const sampler = () => s().mode as SamplingMode;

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

  it('on Lab, Tab goes round its step buttons as round any tab’s controls; Esc gives the keys back', async () => {
    await openEdit('Lab');
    const was = frame().steps.d;
    await press('Tab');
    expect(focused()).toBe('lab.density.increase');
    await press('Space');
    expect(frame().steps.d).toBe(was + 1);
    // The correction keys are off while a control has focus (FR-KEY-07).
    await press('KeyW');
    expect(frame().steps.d).toBe(was + 1);
    await press('Tab');
    expect(focused()).toBe('lab.density.decrease');
    await press('Shift+Tab');
    await press('Shift+Tab');
    expect(focused()).toBe('saveRecipe');
    await press('Tab');
    expect(focused()).toBe('lab.density.increase');
    await press('Escape');
    expect(focused()).toBeNull();
    await press('KeyW');
    expect(frame().steps.d).toBe(was + 2);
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
    const line = () => document.querySelector('[data-component="FrameLine"]')?.textContent;
    expect(line()).toBeUndefined();
    await press('Ctrl+KeyB');
    expect(document.querySelector('[data-component="EditSidebar"]')).toBeNull();
    expect(localStorage.getItem('fc.sbHidden')).toBe('1');
    // The readouts stay, under the picture: the frame, its state, its steps and its EV.
    expect(line()).toMatch(/^FRAME 16 {2}· {2}CORRECTED {2}· {2}D\+2 M−1 {2}· {2}EV [+−±]\d\.\d {2}· {2}\w/);
    await press('Ctrl+KeyB');
    expect(document.querySelector('[data-component="EditSidebar"]')).not.toBeNull();
    expect(line()).toBeUndefined();
  });
});

describe('the samplers', () => {
  it('Manual starts the base eyedropper; ↵ uses the rebate under the rectangle, for every frame', async () => {
    await openEdit('Base');
    await focusControl('baseMode');
    await press('ArrowUp');
    expect(s().mode).toMatchObject({ kind: 'base', negative: true });
    expect(document.querySelector('[data-component="CaptureView"]')).not.toBeNull();
    // It starts on the rebate just outside the frame detection found.
    expect(sampler().probe).toMatchObject({ on: 'rebate' });
    // Up off the film, ten steps at a time: the holder isn't film base.
    for (let i = 0; i < 3; i++) await press('Shift+ArrowUp');
    expect(sampler().probe).toMatchObject({ on: 'holder' });
    await press('Enter');
    expect(s().toastMsg).toMatch(/sample the unexposed film edge/);
    expect(variant().base.mode).toBe('auto');
    // Back down onto the rebate; N and Ctrl = change the view.
    for (let i = 0; i < 3; i++) await press('Shift+ArrowDown');
    expect(sampler().probe).toMatchObject({ on: 'rebate' });
    await press('KeyN');
    expect(sampler().negative).toBe(false);
    await press('Ctrl+Equal');
    expect(sampler().zoom).toBe(2);
    await press('Alt+ArrowRight');
    expect(sampler().region.w).toBeCloseTo(0.085);
    await press('Enter');
    expect(s().mode).toBeNull();
    expect(variant().base).toMatchObject({ mode: 'manual', frame: 16 });
    expect(s().toastMsg).toBe('Film base from frame 16’s rebate, for every frame');
  });

  it('Ctrl+Z undoes the rectangle’s moves, a run at a time; how the capture shows stays', async () => {
    await openEdit('Base');
    holdClock();
    runCommand('edit.sampleBase');
    await settle();
    const start = sampler().region;
    for (let i = 0; i < 2; i++) await press('ArrowRight');
    const moved = sampler().region;
    await press('Alt+ArrowDown');
    await press('KeyN');
    await press('Ctrl+Equal');
    await press('Ctrl+KeyZ');
    expect(sampler()).toMatchObject({ region: moved, negative: false, zoom: 2 });
    await press('Ctrl+KeyZ');
    expect(sampler().region).toEqual(start);
    expect(sampler().probe).toMatchObject({ on: 'rebate' });
    await press('Ctrl+Shift+KeyZ');
    expect(sampler().region).toEqual(moved);
  });

  it('Esc, or another tab, cancels a sampler', async () => {
    await openEdit('Base');
    await focusControl('baseMode');
    await press('ArrowUp');
    await press('Escape');
    expect(s().mode).toBeNull();
    runCommand('edit.sampleBase');
    expect(s().mode).not.toBeNull();
    await press('Digit1');
    expect(s().mode).toBeNull();
  });

  it('Pick neutral shows the steps it would set, and ↵ sets them', async () => {
    await openEdit();
    s().openPalette();
    s().setPaletteQuery('pick neutral');
    runCommand('palette.run');
    await settle();
    expect(s().mode).toMatchObject({ kind: 'neutral' });
    const probe = sampler().probe;
    expect(probe).toMatchObject({ kind: 'neutral' });
    await press('ArrowLeft');
    await press('Enter');
    expect(s().mode).toBeNull();
    expect(s().toastMsg).toMatch(/^Neutral picked: C[+−0]/);
    const { c, m, y } = frame().steps;
    expect({ c, m, y }).toEqual(probe?.kind === 'neutral' && { c: probe.steps.c, m: probe.steps.m, y: probe.steps.y });
  });

  it('G picks neutral; on B&W, which has no colour steps, it does nothing (FR-LAB-18)', async () => {
    await openEdit();
    await press('KeyG');
    expect(s().mode).toMatchObject({ kind: 'neutral' });
    await press('Escape');
    await act(async () => {
      await s().openScan('hp', 0); // HP5
      useApp.setState({ screen: 'detail' });
    });
    await settle();
    await press('KeyG');
    expect(s().mode).toBeNull();
  });
});

describe('the frame panel', () => {
  const live = () =>
    [...document.querySelectorAll<HTMLButtonElement>('[data-component="SidebarFrame"] button')]
      // The zoom's are the light table's, drawn here.
      .filter((b) => !b.closest('[data-component="ZoomControl"]'))
      .map((b) => `${b.textContent?.split(' ')[0]} ${b.disabled ? 'off' : 'on'}`);

  it('its buttons wait while a mode is open, whose ↵ and ⌫ they name (#626)', async () => {
    await openEdit();
    expect(live()).toEqual(['Accept on', 'Prev on', 'Skip on', 'Reset on']);
    await press('KeyC');
    expect(s().mode?.kind).toBe('crop');
    expect(live()).toEqual(['Accept off', 'Prev off', 'Skip off', 'Reset off']);
    await press('Escape');
    expect(live()).toEqual(['Accept on', 'Prev on', 'Skip on', 'Reset on']);
  });

  it('says once the roll’s last frame is decided, and how to export it, as Review’s button turns orange (#594)', async () => {
    await openEdit(); // frame 16: it and every frame after it are still to decide
    const last = d().open!.frameIds.length - 1;
    for (let i = 15; i < last; i++) await press('Enter');
    expect(s().active).toBe(last);
    expect(s().toastMsg ?? '').not.toMatch(/Every frame/);
    await press('KeyX');
    expect(s().toastMsg).toBe(`Every frame decided · ${keyLabel('export.open')} exports`);
    // Only a decision that ends the roll says it: ↵ on the skipped frame leaves every frame decided, as it was.
    await act(async () => s().toast('Something else'));
    await press('Enter');
    expect(frame().edit.state).not.toBe('auto');
    expect(s().toastMsg).toBe('Something else');
  });
});

describe('the Preferences sheet', () => {
  it('Ctrl , opens it on its first control, with the same keys; Esc lets go of a control focus moved to, then closes it', async () => {
    await openEdit();
    await press('Ctrl+Comma');
    expect(s().overlay).toBe('prefs');
    // The theme first: a stray key changes what shows at once, never the keys.
    expect(focused()).toBe('theme');
    await press('ArrowDown');
    expect(d().preferences!.theme).toBe('auto');
    await focusOn('keyPreset');
    // ↓ stops at the first choice: the preset stays, and nothing is said.
    await press('ArrowDown');
    expect(d().preferences!.keys).toBe('letters');
    expect(s().toastMsg).toBeNull();
    await press('ArrowUp');
    expect(d().preferences!.keys).toBe('numpad');
    expect(s().toastMsg).toMatch(/^Numpad keys: Num 7 is \+D · Letters again in Preferences/);
    await focusOn('stepDensity');
    await press('ArrowUp');
    expect(d().preferences!.lab.stepDensity).toBeCloseTo(0.055);
    await press('Backspace');
    expect(d().preferences!.lab.stepDensity).toBeCloseTo(0.05);
    await press('Escape');
    expect([s().overlay, document.activeElement?.getAttribute('data-component')]).toEqual([
      'prefs',
      'PreferencesSheet',
    ]);
    await press('Escape');
    expect(s().overlay).toBeNull();
  });

  it('Esc on the control it opened on closes it', async () => {
    await openEdit();
    await press('Ctrl+Comma');
    await press('ArrowDown');
    expect(focused()).toBe('theme');
    await press('Escape');
    expect(s().overlay).toBeNull();
  });

  it('a new key preset keeps the focus on Key preset, and the keys on show follow it (#631)', async () => {
    await openEdit();
    const accept = () =>
      [...document.querySelectorAll('[data-component="SidebarFrame"] button')].find((b) =>
        b.textContent?.startsWith('Accept'),
      )!.textContent;
    expect(accept()).toBe(`Accept ${keyLabel('frame.accept')}`);
    const letters = accept();
    await press('Ctrl+Comma');
    const preset = document.querySelector<HTMLElement>('[data-ctl="keyPreset"]')!;
    act(() => preset.focus());
    await press('ArrowUp');
    expect(d().preferences!.keys).toBe('numpad');
    // The same element, not one mounted again: the sheet's open focus didn't run again.
    expect(document.activeElement).toBe(preset);
    expect(document.querySelector('[data-ctl="keyPreset"]')).toBe(preset);
    expect(accept()).toBe(`Accept ${keyLabel('frame.accept')}`);
    expect(accept()).not.toBe(letters);
  });

  it('sets the theme and the UI’s scale with the same keys (NFR-ACC-01)', async () => {
    await openEdit();
    await press('Ctrl+Comma');
    // ↑ is the next choice, as on every control; the theme has the focus as the sheet opens.
    expect(focused()).toBe('theme');
    await press('ArrowUp');
    await press('ArrowUp');
    expect(d().preferences!.theme).toBe('highContrast');
    expect(document.documentElement.dataset.contrast).toBe('high');
    await focusOn('uiScale');
    await press('ArrowUp');
    expect(d().preferences!.uiScale).toBe(125);
    expect(recorded.scales.at(-1)).toBe(1.25);
  });

  it('turns the skipping of blank frames off (FR-LAB-19)', async () => {
    await openEdit();
    await press('Ctrl+Comma');
    expect(d().preferences!.skipBlanks).toBe(true);
    await focusOn('skipBlanks');
    await press('ArrowUp');
    expect(d().preferences!.skipBlanks).toBe(false);
  });
});

describe('the exposure hint', () => {
  const hint = () => document.querySelector('[data-component="ExposureHint"]')?.textContent;
  it('names the steps to try by their keys, in the sign convention in use (FR-LAB-05)', async () => {
    await openEdit('Lab');
    expect(hint()).toBe('No clipping');
    for (let i = 0; i < 3; i++) await press('Shift+KeyW');
    expect(hint()).toBe('Try S (lighter) or D (less contrast)');
    const prefs = d().preferences!;
    await act(async () => {
      await backend().call({
        type: 'setPreferences',
        preferences: { ...prefs, steps: { ...prefs.steps, invertDensity: true } },
      });
    });
    await settle();
    expect(hint()).toBe('Try W (lighter) or D (less contrast)');
  });
});

describe('the Lab tab on B&W (FR-LAB-13)', () => {
  const lab = () => document.querySelector('[data-component="StepReadoutLarge"]')!;
  const steps = () =>
    [...lab().querySelectorAll('[data-component="StepColumn"]')].map((c) => c.firstElementChild!.textContent);
  const colour = () => [...lab().querySelectorAll('[data-ctl="pickNeutral"], [data-ctl="resetColour"]')].length;
  const dot = () => !!document.querySelector('[role="tab"][aria-selected="true"] .bg-accent');
  const process = (value: string) => act(() => s().control('process', { type: 'set', value }));

  it('draws D and K alone; the steps C-41 gave stay, unused, and come back with it', async () => {
    await openEdit('Lab'); // CineStill 16: D+2 M−1
    await press('KeyS');
    await press('KeyS');
    expect(steps()).toEqual(['Density', 'Contrast', 'Saturation', 'Cyan', 'Magenta', 'Yellow']);
    expect(lab().textContent).toContain('COLOUR');
    expect(colour()).toBe(2);
    expect(dot()).toBe(true);
    await process('bw');
    await settle();
    expect(steps()).toEqual(['Density', 'Contrast']);
    expect(lab().textContent).not.toContain('COLOUR');
    expect(colour()).toBe(0);
    expect(visiblePalette(s()).map((i) => i.command)).not.toContain('edit.resetColour');
    // M−1 is all it has: nothing on show has changed.
    expect(dot()).toBe(false);
    await process('c41');
    await settle();
    expect(steps()).toHaveLength(6);
    expect(frame().steps).toMatchObject({ d: 0, m: -1 });
    expect(dot()).toBe(true);
  });
});

describe('the histogram (FR-VIEW-02)', () => {
  const parade = () => document.querySelector('[data-component="SidebarHistogram"] [data-component="Histogram"]');
  it('draws R, G and B under the controls, and B&W’s one channel', async () => {
    await openEdit('Lab');
    expect(parade()?.textContent).toContain('HISTOGRAM');
    expect(parade()?.textContent).toContain('R · G · B');
    expect(frame().stats?.histogram).toHaveLength(3);
    // The Levels tab has its own, with the levels on it.
    await press('Digit3');
    expect(
      document.querySelector('[data-component="SidebarHistogram"] [data-component="LevelsHistogram"]'),
    ).not.toBeNull();
    await press('Digit1');
    await act(async () => {
      await s().openScan('hp', 0); // HP5
      useApp.setState({ screen: 'detail' });
    });
    await settle();
    expect(parade()?.textContent).toContain('LUMINANCE');
    expect(frame().stats?.histogram).toHaveLength(1);
  });
});

describe('the hint line', () => {
  const line = () => document.querySelector('[data-component="KeyHintLine"]')?.textContent ?? '';

  it('names the step keys only with the sidebar hidden, the same on every tab', async () => {
    await openEdit('Frame');
    expect(line()).not.toContain('D K S ±');
    expect(line()).toContain('×4');
    await press('Ctrl+KeyB');
    expect(line()).toContain('D K S ±');
    // Shown again: the window remembers it for the tests after.
    await press('Ctrl+KeyB');
  });
});
