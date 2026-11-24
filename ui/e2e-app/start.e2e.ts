// NFR-REL-03: a start that can't read one of the app's own files shows why
// in the window, instead of the app closing at once. Here a preferences.json
// saved by a newer version, as after going back to an older build: the page
// names it and says what to do, and the file is left as it was.
import { browser, expect } from '@wdio/globals';
import fs from 'node:fs';
import path from 'node:path';
import { crash, logText, relaunch } from './app';

describe('a start on a file it can’t read', function () {
  this.timeout(5 * 60_000);

  it('says which, and what to do, and changes nothing', async () => {
    const file = path.join(process.env.HALID_DIR!, 'config', 'preferences.json');
    await crash();
    const newer = JSON.stringify({ schemaVersion: 99, preferences: {} });
    fs.writeFileSync(file, newer);
    await relaunch();
    const page = browser.$('[data-component="FailurePage"]');
    await expect(page).toHaveText(expect.stringContaining('Halid couldn’t start'));
    await expect(page).toHaveText(
      expect.stringContaining('preferences.json was saved by a newer version of Halid, and this one can’t read it.'),
    );
    await expect(page).toHaveText(expect.stringContaining(file));
    await expect(browser.$('button=Quit')).toBeExisting();
    expect(fs.readFileSync(file, 'utf8')).toBe(newer);
    expect(logText()).toMatch(/Halid couldn't start: .*preferences\.json: schemaVersion 99 is newer/);
  });
});
