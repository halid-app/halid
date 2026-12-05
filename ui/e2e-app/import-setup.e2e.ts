// The import's setup step on the real app (FR-IMP-06): the folder's flat-field as its picture.
import { browser, expect } from '@wdio/globals';
import fs from 'node:fs';
import path from 'node:path';
import { dispatch, dropFolder, importRoll, press, text } from './app';

describe('the import’s scan setup step', () => {
  let roll = '';

  // A roll of its own, shot last so it's first, and a setup: whatever ran before, the folder step holds the import (FR-IMP-11).
  before(async () => {
    ({ roll } = await importRoll('Import setup', '2026-09-10'));
  });

  after(async () => {
    // A new import, then out: the folder isn't kept for the import test's Ctrl+I to come back to.
    await press('Ctrl+KeyI', 'Escape');
    if (roll) await dispatch({ type: 'removeFromLibrary', target: { type: 'roll', roll }, apply: true });
  });

  it('shows the flat-field found in the folder, as the engine pictures it', async () => {
    // A copy of the fixture's roll, with its flat-field among the frames.
    const fixture = process.env.FC_E2E_FIXTURE!;
    const folder = path.join(fixture, '..', 'scans', 'with its flat');
    fs.cpSync(path.join(fixture, 'c41-bayer', 'roll'), folder, { recursive: true });
    fs.copyFileSync(path.join(fixture, 'c41-bayer', 'flat.dng'), path.join(folder, 'flat.dng'));
    await press('Ctrl+KeyI');
    await dropFolder(folder);
    await browser.waitUntil(async () => (await text('[data-component="FolderContents"]')).includes('FLAT-FIELD'), {
      timeoutMsg: 'the folder step found no flat-field',
    });
    await press('KeyU');
    const picture = browser.$('[data-component="FlatFieldPicture"]');
    await expect(picture).toHaveAttribute('data-state', 'shown');
    await expect(picture.$('img')).toHaveAttribute('alt', 'The flat-field flat.dng');
    // The engine's picture of the 1200 × 800 capture: its proxy, 600 px across, halved to fit 512 px, landscape.
    const [width, height] = await browser.execute(() => {
      const img = document.querySelector<HTMLImageElement>('[data-component="FlatFieldPicture"] img')!;
      return [img.naturalWidth, img.naturalHeight];
    });
    expect(width).toBe(300);
    expect(height).toBeLessThan(width);
  });
});
