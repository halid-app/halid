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
    // Down to the licences, wherever Help lists them, and only then Enter:
    // on another entry it could open the browser (Report a problem…).
    const licences = browser.$('[data-component="HelpSheet"] [data-command="help.licences"]');
    for (let i = 0; i < 20 && (await licences.getAttribute('aria-selected')) !== 'true'; i++) await press('ArrowDown');
    await expect(licences).toHaveAttribute('aria-selected', 'true');
    await press('Enter');
    await expect(browser.$('[data-component="LicencesDialog"]')).toBeExisting();
    await browser.waitUntil(async () => !(await text('[data-component="LicencesDialog"]')).includes('Reading'));
  });
});
