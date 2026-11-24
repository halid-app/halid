// The import's folder step on the real app (FR-IMP-01, #339): a folder
// dropped on the window is read in the background, the step saying so and
// how far it has got before the frames show, each as its RAW file's own
// thumbnail. WebDriver can't drive the native folder picker or a native
// drop, so the drop is the event Tauri sends the webview for one. And a
// frame imported shows its file's embedded preview (FR-IMP-03). Both come
// over the engine's previews protocol (SPEC §9.4), a path in the URL.
import { browser, expect } from '@wdio/globals';
import fs from 'node:fs';
import path from 'node:path';
import type { RollId } from '../src/backend/contract.gen';
import { dispatch, importRoll, press, text } from './app';

/** The previews protocol as the webview reaches it: Windows serves it as http://fc.localhost. */
const PREVIEWS = process.platform === 'win32' ? 'http://fc.localhost/' : 'fc://localhost/';

/** A synthetic RAW's preview is a fifth of its 1200 px wide capture (`halid_io::dng::write_linear`). */
const PREVIEW_WIDTH = 240;

describe('the import’s folder step', () => {
  let imported: RollId | undefined;
  after(async () => {
    await press('Escape');
    // The persistence test picks the first roll: take this one out, from the library, as a user would.
    if (imported) await dispatch({ type: 'removeFromLibrary', target: { type: 'roll', roll: imported }, apply: true });
  });

  it('says a dropped folder is being read, then shows its frames', async () => {
    // From a new import: the frames of a folder an earlier test left on show
    // would end the watch before the read is seen.
    await press('Ctrl+KeyI');
    await browser.waitUntil(async () => (await text('[data-screen-label="Import"]')).includes('No folder chosen'), {
      timeoutMsg: 'the folder still on show',
    });
    // A name the URL has to encode.
    const folder = path.join(process.env.FC_E2E_FIXTURE!, '..', 'scans', 'dropped · roll 12');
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
    // The first frame is its file's own thumbnail.
    const first = '[data-component="FolderContents"] [data-component="Frame"] img';
    await browser.waitUntil(
      () => browser.execute((s) => (document.querySelector<HTMLImageElement>(s)?.naturalWidth ?? 0) > 0, first),
      { timeoutMsg: 'no thumbnail showed' },
    );
    const [width, height] = await browser.execute((s) => {
      const img = document.querySelector<HTMLImageElement>(s)!;
      return [img.naturalWidth, img.naturalHeight];
    }, first);
    expect(width).toBe(PREVIEW_WIDTH);
    expect(height).toBeLessThan(width);
    // A new import starts with no folder.
    await press('Ctrl+KeyI');
    await expect(browser.$('[data-component="FolderContents"]')).not.toBeExisting();
    await browser.waitUntil(async () => (await text('[data-screen-label="Import"]')).includes('No folder chosen'), {
      timeoutMsg: 'the folder still on show',
    });
  });

  it('serves a frame’s embedded preview, shown until it is converted', async () => {
    // Shot after the other specs' rolls, so the library shows it first.
    const { roll, scan } = await importRoll('Embedded previews', '2026-09-06');
    imported = roll;
    const [width, height] = await browser.executeAsync(
      (url: string, done: (size: number[]) => void) => {
        const img = new Image();
        img.onload = () => done([img.naturalWidth, img.naturalHeight]);
        img.onerror = () => done([0, 0]);
        img.src = url;
      },
      `${PREVIEWS}embedded/${encodeURIComponent(scan)}/f001`,
    );
    expect(width).toBe(PREVIEW_WIDTH);
    expect(height).toBeLessThan(width);
  });
});
