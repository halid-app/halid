// FR-LIB-11: a moved folder goes offline at the next key or on focus; Locate… goes straight to the engine.
import fs from 'node:fs';
import { browser, expect } from '@wdio/globals';
import {
  dispatch,
  importRoll,
  moveFolder,
  press,
  savedRoll,
  toLibrary,
  waitForConverted,
  waitForDisk,
  waitForSave,
} from './app';
import { slow } from './slow';

describe('relinking (FR-LIB-11)', function () {
  // Past mocha's two minutes on a slow runner; set here, as WebdriverIO ignores a test's own.
  this.timeout(10 * 60_000);

  const NAME = 'Relink';
  let folder = '';

  before(async () => {
    // Shot last, so it's first in the library.
    ({ folder } = await importRoll(NAME, '2026-09-04'));
  });

  after(async () => {
    // The persistence test picks the first roll: take this one out, from the library, as a user would.
    await toLibrary();
    const roll = savedRoll(NAME);
    if (roll) await dispatch({ type: 'removeFromLibrary', target: { type: 'roll', roll: roll.id }, apply: true });
  });

  it('a folder moved while the app runs goes offline at the next key or focus, and comes back with every setting', async () => {
    await press('KeyO');
    await expect(browser.$('[data-component="ReviewGrid"]')).toBeExisting();
    await waitForConverted();
    await press('KeyZ');
    await expect(browser.$('[data-component="LightTable"]')).toBeExisting();
    // Frame 1: D+2, accepted; frame 2: skipped. Each moves on (FR-LAB-06).
    await press('KeyW', 'KeyW', 'Enter', 'KeyX');
    const saved = await waitForSave(
      folder,
      (v) => v.frames.f001?.state === 'accepted' && v.frames.f002?.state === 'skipped',
    );

    const moved = `${folder} moved`;
    await moveFolder(folder, moved);
    // A key runs at once and its folder is looked for after it (SPEC §9.3): that edit is kept, the next refused, and no folder made in its place.
    await press('KeyW'); // frame 3, where the skip moved on to
    await expect(browser.$('[data-component="ScanHeader"]')).toHaveText(expect.stringContaining('OFFLINE'));
    await press('KeyW');
    await browser.pause(slow(1500));
    expect(fs.existsSync(folder)).toBe(false);
    await browser.execute(() => window.dispatchEvent(new Event('focus')));
    await expect(browser.$('[data-component="ScanHeader"]')).toHaveText(expect.stringContaining('OFFLINE'));

    const scan = savedRoll(NAME)!.scans[0].id;
    expect(await dispatch({ type: 'relinkScan', scan, path: moved })).toEqual({
      type: 'relinked',
      scan,
      others: [],
      wroteState: false,
    });
    await waitForDisk(() => savedRoll(NAME)!.scans[0].path.endsWith(' moved'), 'the new path');
    await expect(browser.$('[data-component="ScanHeader"]')).not.toHaveText(expect.stringContaining('OFFLINE'));
    const kept = saved.frames.f003!;
    expect((await waitForSave(moved, (v) => v.frames.f003?.lab.d === 1)).frames).toEqual({
      ...saved.frames,
      f003: { ...kept, state: 'corrected', lab: { ...kept.lab, d: 1 } },
    });
    // And it takes edits again, saved where it is now.
    await press('KeyW');
    await waitForSave(moved, (v) => v.frames.f003?.lab.d === 2);
  });
});
