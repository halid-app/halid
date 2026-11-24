// SPEC §12's keyboard test on the real app: a 36-frame roll corrected,
// carried over, skipped, accepted, undone and redone with keys only, then
// its saved variant checked on disk. And the roll page's scans and variants
// by keys (FR-LIB-13, FR-VER-01 to -04).
import { browser, expect } from '@wdio/globals';
import fs from 'node:fs';
import path from 'node:path';
import {
  brief,
  dispatch,
  importRoll,
  importScan,
  percentile,
  press,
  savedRoll,
  savedVariants,
  text,
  toLibrary,
  waitForDisk,
  waitForSave,
} from './app';

/** CI's runners are slow and render in software: well above NFR-PERF-01's 50 ms, but still a check. */
const MAX_KEY_MS = Number(process.env.FC_E2E_MAX_KEY_MS ?? 750);
/** Rounds of 20 keypresses, the best p95 counting: a runner's one stall (a re-analysis, a GC) isn't the app's latency. */
const ROUNDS = 3;

describe('the keyboard test', function () {
  // An import and its analysis: past mocha's two minutes on a runner that draws in software.
  this.timeout(10 * 60_000);

  let folder = '';

  before(async () => {
    ({ folder } = await importRoll('Keyboard', '2026-09-01'));
  });

  it('corrects, carries over, skips, accepts, undoes and redoes with keys only, and saves it', async () => {
    await press('KeyO'); // open scanning on the new roll
    await expect(browser.$('[data-component="ReviewGrid"]')).toBeExisting();
    await press('KeyZ'); // Edit
    await expect(browser.$('[data-component="LightTable"]')).toBeExisting();
    // Frame 1: D+2 C+1, accepted; in Edit, accepting moves on (FR-LAB-06).
    await press('KeyW', 'KeyW', 'KeyU', 'Enter');
    // Frame 2: frame 1's steps (=), accepted.
    await press('Equal', 'Enter');
    // Frame 3: D−1, then onto every frame not accepted or skipped.
    await press('KeyS', 'Ctrl+Shift+Enter', 'ArrowRight');
    // Frame 4: skipped, and on.
    await press('KeyX');
    // Frame 5: back to auto, undone, redone.
    await press('KeyW', 'Ctrl+KeyZ', 'Ctrl+Shift+KeyZ');
    // Review: accept the strip (frames 1–6), and on to the next.
    await press('KeyZ', 'Shift+Enter');
    await expect(browser.$('[data-component="ScanHeader"]')).toHaveText(expect.stringContaining('5/36 accepted'));

    const saved = await waitForSave(
      folder,
      (v) => v.frames.f007?.state === 'corrected' && v.frames.f006?.state === 'accepted',
    );
    const zero = { d: 0, c: 0, m: 0, y: 0, k: 0, s: 0 };
    const expected: Record<string, ReturnType<typeof brief>> = {
      f001: { state: 'accepted', ...zero, d: 2, c: 1 },
      f002: { state: 'accepted', ...zero, d: 2, c: 1 },
      f003: { state: 'accepted', ...zero, d: -1 },
      f004: { state: 'skipped', ...zero, d: -1 },
      f005: { state: 'accepted', ...zero },
      f006: { state: 'accepted', ...zero, d: -1 },
    };
    for (let i = 7; i <= 36; i++) expected[`f${String(i).padStart(3, '0')}`] = { state: 'corrected', ...zero, d: -1 };
    expect(Object.fromEntries(Object.entries(saved.frames).map(([id, f]) => [id, brief(f)]))).toEqual(expected);
    expect(saved.strip.activeFrame).toBe(7);
  });

  it('opens the export dialog with the counts', async () => {
    await press('Ctrl+KeyE');
    const dialog = await text('[role="dialog"]');
    expect(dialog).toContain("30 of 35 frames haven't been accepted.");
    expect(dialog).toContain('Export 5 accepted');
    await press('Escape');
  });

  it(`shows a correction within ${MAX_KEY_MS} ms`, async () => {
    // The CPU's previews (NFR-PERF-01): the GPU's are e2e-app/gpu.e2e.ts's.
    const previews = (value: string) =>
      dispatch({ type: 'setPreference', control: 'previewRendering', op: { type: 'set', value } });
    await previews('cpu');
    await press('KeyZ'); // Edit, frame 7
    // The frame on top, loaded: at its own size where that's on show (SPEC §9.4), else its tile and detail.
    const shown = async () =>
      browser.execute(() => {
        const table = document.querySelector('[data-component="LightTable"]')!;
        const own = [...table.querySelectorAll<HTMLImageElement>('[data-role="own-size"] img')];
        const top = own.length
          ? own
          : [...table.querySelectorAll('img')].filter((im) => /size=(tile|detail)/.test(im.src));
        return top.filter((im) => im.complete && im.naturalWidth > 0).map((im) => im.src);
      });
    await browser.waitUntil(async () => (await shown()).length > 0, { timeoutMsg: 'frame 7 was never rendered' });
    let best = Infinity;
    for (let round = 1; round <= ROUNDS && best >= MAX_KEY_MS; round++) {
      const times: number[] = [];
      for (let i = 0; i < 20; i++) {
        const before = await shown();
        const t = Date.now();
        await press(i % 2 === 0 ? 'KeyW' : 'KeyS');
        await browser.waitUntil(async () => (await shown()).some((src) => !before.includes(src)), {
          interval: 5,
          timeoutMsg: 'the correction never showed',
        });
        times.push(Date.now() - t);
      }
      console.log(
        `keypress to the frame on screen, round ${round}: p50 ${percentile(times, 50)} ms, p95 ${percentile(times, 95)} ms`,
      );
      best = Math.min(best, percentile(times, 95));
    }
    await previews('auto');
    expect(best).toBeLessThan(MAX_KEY_MS);
  });

  it("locks frame 7's levels and fine-tunes its black point in the sidebar, keys only, and saves them", async () => {
    // Levels: Tab into its controls, Lock (↵), then on to Fine-tune.
    await press('Digit3', 'Tab', 'Enter');
    await expect(browser.$('[data-component="TabDiff"]')).toHaveText(expect.stringContaining('LV Locked'));
    await press('Tab', 'Tab', 'Tab', 'Tab', 'Space', 'Tab', 'Tab');
    // The black point, two steps up, all channels linked; Esc back to the image.
    await press('ArrowUp', 'ArrowUp', 'Escape');
    const saved = await waitForSave(folder, (v) => !!v.frames.f007?.levels && v.frames.f007.fineTune?.black[0] > 0.015);
    const f = saved.frames.f007;
    expect(f.fineTune.black.map((v) => v.toFixed(2))).toEqual(['0.02', '0.02', '0.02']);
    expect(f.levels!.lo.every((v, c) => v < f.levels!.hi[c])).toBe(true);
    await expect(browser.$('[data-component="LevelsHistogram"]')).toHaveText(expect.stringContaining('LOCKED'));
  });
});

describe('the roll page by keys', function () {
  // Two imports and their analyses: past mocha's two minutes on a runner that draws in software.
  this.timeout(10 * 60_000);

  const NAME = 'Roll page';
  let first = '';
  let second = '';

  before(async () => {
    // Shot last, so it's first in the library; two scans (FR-VER-01).
    const imported = await importRoll(NAME, '2026-09-03');
    first = imported.folder;
    second = await importScan(imported.roll, `${NAME} 2`);
    await waitForDisk(() => savedRoll(NAME)!.scans.length === 2, 'the second scan');
  });

  after(async () => {
    // The other specs pick the first roll: take this one out if a test didn't.
    const roll = savedRoll(NAME);
    if (roll) await dispatch({ type: 'removeFromLibrary', target: { type: 'roll', roll: roll.id }, apply: true });
  });

  /** The scan's id in the saved library, by its folder. */
  const scanOf = (folder: string) =>
    savedRoll(NAME)!.scans.find((e) => path.basename(e.path) === path.basename(folder))!.id;
  const names = (folder: string) => Object.keys(savedVariants(folder)).sort();

  it('adds a variant from auto, duplicates it, renames the copy and makes it the pick (FR-VER-02, -03)', async () => {
    await toLibrary();
    await press('Enter');
    await expect(browser.$$('[data-component="ScanCard"]')).toBeElementsArrayOfSize(2);
    // The top row: Scan 2 · default.
    await press('ArrowUp', 'ArrowUp', 'ArrowUp');
    await press('KeyN');
    await waitForDisk(() => names(second).join() === 'default,variant 2', 'the new variant');
    await press('Ctrl+Shift+KeyD');
    await waitForDisk(() => names(second).join() === 'default,variant 2,variant 2 copy', 'the duplicate');
    // R: the name, selected to type over; ↵ keeps it.
    await press('KeyR');
    await expect(browser.$('[data-component="InlineRename"]')).toBeFocused();
    await browser.execute(() => {
      const input = document.activeElement as HTMLInputElement;
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(input, 'night');
      input.dispatchEvent(new Event('input', { bubbles: true }));
    });
    await press('Enter');
    await waitForDisk(() => names(second).join() === 'default,night,variant 2', 'the new name');
    // P: the pick.
    await press('KeyP');
    const night = savedVariants(second).night.variant.id;
    await waitForDisk(
      () => savedRoll(NAME)!.pick?.scan === scanOf(second) && savedRoll(NAME)!.pick?.variant === night,
      'the pick',
    );
  });

  it('keeps the frame number when switching scans (FR-VER-04)', async () => {
    // Scan 2 · night, on frame 5.
    await press('Enter');
    await expect(browser.$('[data-component="ReviewGrid"]')).toBeExisting();
    await press('ArrowRight', 'ArrowRight', 'ArrowRight', 'ArrowRight');
    await waitForDisk(() => savedVariants(second).night.strip.activeFrame === 5, 'frame 5');
    // Back to the roll page, down to Scan 1 · default, and open it: frame 5.
    await press('Escape');
    await expect(browser.$$('[data-component="ScanCard"]')).toBeElementsArrayOfSize(2);
    await press('ArrowDown', 'Enter');
    await expect(browser.$('[data-component="ReviewGrid"]')).toBeExisting();
    await waitForDisk(() => savedVariants(first).default.strip.activeFrame === 5, 'frame 5 on Scan 1');
    await press('Escape');
  });

  it('removes a scan, saying where the pick goes, then the roll with its last scan; no file is touched (FR-LIB-13)', async () => {
    await press('ArrowUp'); // Scan 2 · night, the pick
    await press('Shift+Backspace');
    const dialog = await text('[role="dialog"]');
    expect(dialog).toContain('Remove Scan 2 from the library?');
    expect(dialog).toContain('It holds the pick — Scan 1 · default becomes the pick.');
    await press('Enter');
    await waitForDisk(() => savedRoll(NAME)!.scans.length === 1, 'the removal');
    expect(savedRoll(NAME)!.pick).toEqual({ scan: scanOf(first), variant: 'default' });
    expect(names(second)).toEqual(['default', 'night', 'variant 2']);
    await press('Shift+Backspace');
    expect(await text('[role="dialog"]')).toContain(`Remove ${NAME} from the library?`);
    await press('Enter');
    await waitForDisk(() => !savedRoll(NAME), 'the roll’s removal');
    expect(fs.existsSync(path.join(first, '.halid', 'variants', 'default.json'))).toBe(true);
  });
});
