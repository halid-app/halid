// Help on the real app (FR-HELP-03): F1 opens it with the app's version, on
// every platform; and a build without the third-party notices says so.
import { browser, expect } from '@wdio/globals';
import { press, text } from './app';

describe('Help', () => {
  after(async () => {
    await press('Escape', 'Escape');
  });

  it('F1 shows the version, and the licences', async () => {
    await press('F1');
    await expect(browser.$('[data-component="HelpSheet"]')).toBeExisting();
    await browser.waitUntil(async () => /\d+\.\d+\.\d+ · \w+/.test(await text('[data-part="version"]')), {
      timeoutMsg: 'no version',
    });
    for (let i = 0; i < 5; i++) await press('ArrowDown');
    await press('Enter');
    await expect(browser.$('[data-component="LicencesDialog"]')).toBeExisting();
    await browser.waitUntil(async () => !(await text('[data-component="LicencesDialog"]')).includes('Reading'));
  });
});
