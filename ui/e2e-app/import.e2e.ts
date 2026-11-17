// The import's folder step on the real app (FR-IMP-01, #339): a folder
// dropped on the window is read in the background, the step saying so and
// how far it has got before the frames show. WebDriver can't drive the
// native folder picker or a native drop, so the drop is the event Tauri
// sends the webview for one.
import { browser, expect } from '@wdio/globals';
import fs from 'node:fs';
import path from 'node:path';
import { press, text } from './app';

describe('the import’s folder step', () => {
  after(async () => {
    await press('Escape');
  });

  it('says a dropped folder is being read, then shows its frames', async () => {
    // From a new import: the frames of a folder an earlier test left on show
    // would end the watch before the read is seen.
    await press('Ctrl+KeyI');
    await browser.waitUntil(async () => (await text('[data-screen-label="Import"]')).includes('No folder chosen'), {
      timeoutMsg: 'the folder still on show',
    });
    const folder = path.join(process.env.FC_E2E_FIXTURE!, '..', 'scans', 'dropped');
    fs.cpSync(path.join(process.env.FC_E2E_FIXTURE!, 'c41-bayer', 'roll'), folder, { recursive: true });
    // Watched from before the drop: a read of 36 small files is quick.
    const seen = await browser.executeAsync(
      (folder: string, done: (seen: { reading: string[]; frames: number }) => void) => {
        const reading: string[] = [];
        const look = () => {
          const r = document.querySelector('[data-component="FolderReading"]')?.textContent;
          if (r && r !== reading.at(-1)) reading.push(r);
          const frames = document.querySelectorAll('[data-component="FolderContents"] [data-component="Frame"]');
          if (frames.length && !r) {
            watch.disconnect();
            done({ reading, frames: frames.length });
          }
        };
        const watch = new MutationObserver(look);
        watch.observe(document.body, { subtree: true, childList: true, characterData: true });
        void window.__TAURI_INTERNALS__.invoke('plugin:event|emit', {
          event: 'tauri://drag-drop',
          payload: { paths: [folder], position: { x: 10, y: 10 } },
        });
      },
      folder,
    );
    expect(seen.reading[0]).toBe('Reading 0 of 36 RAW files');
    expect(seen.reading.every((r) => /^Reading \d+ of 36 RAW files$/.test(r))).toBe(true);
    expect(seen.frames).toBe(36);
    await expect(browser.$('[data-component="FolderReading"]')).not.toBeExisting();
    // A new import starts with no folder.
    await press('Ctrl+KeyI');
    await expect(browser.$('[data-component="FolderContents"]')).not.toBeExisting();
    await browser.waitUntil(async () => (await text('[data-screen-label="Import"]')).includes('No folder chosen'), {
      timeoutMsg: 'the folder still on show',
    });
  });
});
