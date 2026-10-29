// SPEC §12's persistence test: edits autosaved, one more edit, the app
// killed before it can save that one, then relaunched: it comes back to the
// last autosave, schema v3's settings too (the S step, a locked frame). The
// log kept both starts and the accept (FR-HELP-04).
import { browser, expect } from '@wdio/globals';
import {
  brief,
  crash,
  importRoll,
  logText,
  press,
  relaunch,
  savedVariant,
  shownInEdit,
  text,
  toLibrary,
  waitForSave,
} from './app';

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
    // Frame 1: D+1, accepted; frame 2: D+2 S+1, its levels locked. Autosaved.
    await press('KeyW', 'Enter', 'KeyW', 'KeyW', 'KeyR', 'Digit3');
    // Locking takes the levels of the frame's last render: once the Levels tab has them.
    await browser.waitUntil(async () => /Now\s*R /.test(await text('[data-component="EditSidebar"]')), {
      timeoutMsg: 'frame 2 never rendered',
    });
    await press('Tab', 'Enter', 'Escape');
    const saved = await waitForSave(
      folder,
      (v) => v.frames.f002?.lab.s === 1 && !!v.frames.f002.levels && v.strip.activeFrame === 2,
    );
    // C+1 on frame 2, and the app dies at once: no time for the 500 ms autosave.
    await press('KeyU');
    await crash();
    expect(savedVariant(folder)).toEqual(saved);

    await relaunch();
    await toLibrary();
    await press('KeyO');
    await expect(browser.$('[data-component="ScanHeader"]')).toHaveText(expect.stringContaining('1/36 accepted'));
    // Frame 2 at D+2 S+1, locked, without the C+1, and the app opens it where the cursor was.
    const f002 = savedVariant(folder)!.frames.f002;
    expect(brief(f002)).toEqual({ state: 'corrected', d: 2, c: 0, m: 0, y: 0, k: 0, s: 1 });
    await press('KeyZ');
    await browser.waitUntil(async () => (await shownInEdit()).includes('f002'), {
      timeoutMsg: 'Edit never showed frame 2',
    });
    await press('Digit3');
    await expect(browser.$('[data-component="TabDiff"]')).toHaveText(expect.stringContaining('LV Locked'));
  });

  it('kept a log of both starts and the accept, across the crash', () => {
    const log = logText();
    expect(log.match(/ INFO {2}halid_app: Halid \S+ on /g)).toHaveLength(2);
    expect(log).toMatch(/ INFO {2}halid::accept: frame f001: 1 changed\n/);
  });
});
