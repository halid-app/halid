// M2's Edit on the real app, keys only, each change checked in the
// saved variant: the S step and v6's keys, the clip points, pick neutral, a
// crop, and copy and paste between frames.
import { browser, expect } from '@wdio/globals';
import { clipboard, dispatch, importRoll, press, savedRoll, toLibrary, typeText, waitForSave } from './app';

describe('Edit by keyboard (M2)', function () {
  // An import and its renders: past mocha's two minutes on a runner that draws in software.
  this.timeout(10 * 60_000);

  const NAME = 'Edit';
  let folder = '';

  before(async () => {
    // Shot last, so it's first in the library.
    ({ folder } = await importRoll(NAME, '2026-09-05'));
    await press('KeyO');
    await expect(browser.$('[data-component="ReviewGrid"]')).toBeExisting();
    await press('KeyZ');
    await expect(browser.$('[data-component="LightTable"]')).toBeExisting();
  });

  after(async () => {
    // The persistence test picks the first roll: take this one out, from the library, as a user would.
    await toLibrary();
    const roll = savedRoll(NAME);
    if (roll) await dispatch({ type: 'removeFromLibrary', target: { type: 'roll', roll: roll.id } });
  });

  it('steps every Lab control with v6’s keys, S included', async () => {
    // Frame 1: W E R U I O, each up once (D K S C M Y).
    await press('KeyW', 'KeyE', 'KeyR', 'KeyU', 'KeyI', 'KeyO');
    const saved = await waitForSave(folder, (v) => v.frames.f001?.lab.y === 1);
    expect(saved.frames.f001.lab).toEqual({ d: 1, k: 1, s: 1, c: 1, m: 1, y: 1 });
    // And down twice: S D F J K L.
    for (const key of ['KeyS', 'KeyD', 'KeyF', 'KeyJ', 'KeyK', 'KeyL']) await press(key, key);
    const down = await waitForSave(folder, (v) => v.frames.f001?.lab.y === -1);
    expect(down.frames.f001.lab).toEqual({ d: -1, k: -1, s: -1, c: -1, m: -1, y: -1 });
  });

  it('copies frame 1’s settings and pastes them onto frame 2', async () => {
    await clipboard('copy');
    await press('ArrowRight');
    await clipboard('paste');
    const saved = await waitForSave(folder, (v) => v.frames.f002?.lab.d === -1);
    expect(saved.frames.f002.lab).toEqual(saved.frames.f001.lab);
    expect(saved.frames.f002.state).toBe('corrected');
  });

  it('raises the low clip point on the Levels tab', async () => {
    // Tab to the frame's levels, past Auto levels from, to the low clip point; ↑ once.
    await press('Digit3', 'Tab', 'Tab', 'Tab', 'ArrowUp', 'Escape');
    const saved = await waitForSave(folder, (v) => v.levels.clipLow > 0.001);
    expect(saved.levels.clipLow).toBeCloseTo(0.0015, 6); // 0.1% and a 0.05% step
  });

  it('picks neutral from the palette', async () => {
    await press('ArrowRight'); // frame 3
    await press('Shift+Semicolon');
    await typeText('Pick neutral');
    await press('Enter');
    await expect(browser.$('[data-component="ModeBar"]')).toBeExisting();
    await press('Enter'); // apply
    const saved = await waitForSave(folder, (v) => v.frames.f003?.state === 'corrected');
    const { c, m, y } = saved.frames.f003.lab;
    expect([c, m, y].some((v) => v !== 0)).toBe(true);
  });

  it('commits a crop', async () => {
    // Crop mode, the left edge pulled in twice, ↵.
    await press('KeyC');
    await expect(browser.$('[data-component="ModeBar"]')).toBeExisting();
    await press('Alt+Shift+ArrowLeft', 'Alt+Shift+ArrowLeft', 'Enter');
    const saved = await waitForSave(folder, (v) => !!v.frames.f003?.geometry.crop);
    expect(saved.frames.f003.geometry.crop!.w).toBeLessThan(1);
  });
});
