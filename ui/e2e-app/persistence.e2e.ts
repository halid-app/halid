// SPEC §12's persistence test: edits autosaved, one more edit, the app
// killed before it can save that one, then relaunched: it comes back to the
// last autosave.
import { browser, expect } from '@wdio/globals';
import { brief, crash, importRoll, press, relaunch, savedVariant, shownInEdit, toLibrary, waitForSave } from './app';

describe('the persistence test', function () {
  // An import, renders and a relaunch: past mocha's two minutes on a slow runner,
  // which draws in software. (WebdriverIO's wrapper ignores a test's own this.timeout.)
  this.timeout(10 * 60_000);

  it('comes back to the last autosave after a crash', async () => {
    const { folder } = await importRoll('Persistence', '2026-09-02');
    // Open scanning, and wait for it: Z only switches to Edit once Review is up.
    await press('KeyO');
    await expect(browser.$('[data-component="ReviewGrid"]')).toBeExisting();
    await press('KeyZ');
    await expect(browser.$('[data-component="LightTable"]')).toBeExisting();
    // Frame 1: D+1, accepted; frame 2: D+2. Autosaved.
    await press('KeyW', 'Enter', 'ArrowRight', 'KeyW', 'KeyW');
    const saved = await waitForSave(folder, (v) => v.frames.f002?.lab.d === 2 && v.strip.activeFrame === 2);
    // C+1 on frame 2, and the app dies at once: no time for the 500 ms autosave.
    await press('KeyU');
    await crash();
    expect(savedVariant(folder)).toEqual(saved);

    await relaunch();
    await toLibrary();
    await press('KeyO');
    await expect(browser.$('[data-component="ScanHeader"]')).toHaveText(expect.stringContaining('1/36 accepted'));
    // Frame 2 at D+2, without the C+1, and the app opens it where the cursor was.
    expect(brief(savedVariant(folder)!.frames.f002)).toEqual({ state: 'corrected', d: 2, c: 0, m: 0, y: 0, k: 0, s: 0 });
    await press('KeyZ');
    await browser.waitUntil(async () => (await shownInEdit()).includes('f002'), {
      timeoutMsg: 'Edit never showed frame 2',
    });
  });
});
