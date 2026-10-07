// SPEC §12's keyboard test on the real app: a 36-frame roll corrected,
// carried over, skipped, accepted, undone and redone with keys only, then
// its saved variant checked on disk.
import { browser, expect } from '@wdio/globals';
import { brief, dispatch, importRoll, percentile, press, text, waitForSave } from './app';

/** CI's runners are slow and render in software: well above NFR-PERF-01's 50 ms, but still a check. */
const MAX_KEY_MS = Number(process.env.FC_E2E_MAX_KEY_MS ?? 750);

describe('the keyboard test', () => {
  let folder = '';

  before(async () => {
    folder = await importRoll('Keyboard', '2026-09-01');
  });

  it('corrects, carries over, skips, accepts, undoes and redoes with keys only, and saves it', async () => {
    await press('KeyO'); // open scanning on the new roll
    await expect(browser.$('[data-component="ReviewGrid"]')).toBeExisting();
    await press('KeyZ'); // Edit
    await expect(browser.$('[data-component="LightTable"]')).toBeExisting();
    // Frame 1: D+2 C+1, accepted.
    await press('KeyW', 'KeyW', 'KeyU', 'Enter', 'ArrowRight');
    // Frame 2: frame 1's steps (=), accepted.
    await press('Equal', 'Enter', 'ArrowRight');
    // Frame 3: D−1, then onto every frame not accepted or skipped.
    await press('KeyS', 'Ctrl+Shift+Enter', 'ArrowRight');
    // Frame 4: skipped.
    await press('KeyX', 'ArrowRight');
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
    const shown = async () =>
      browser.execute(() =>
        [...document.querySelectorAll<HTMLImageElement>('[data-component="LightTable"] img')]
          .filter((im) => im.complete && im.naturalWidth > 0 && im.src.includes('size=tile'))
          .map((im) => im.src),
      );
    await browser.waitUntil(async () => (await shown()).length > 0, { timeoutMsg: 'frame 7 was never rendered' });
    const times: number[] = [];
    for (let i = 0; i < 20; i++) {
      const before = await shown();
      const t = Date.now();
      await press(i % 2 === 0 ? 'KeyW' : 'KeyS');
      await browser.waitUntil(async () => (await shown()).some((src) => !before.includes(src)), {
        interval: 5,
        timeoutMsg: 'the new tile never showed',
      });
      times.push(Date.now() - t);
    }
    console.log(`keypress to tile on screen: p50 ${percentile(times, 50)} ms, p95 ${percentile(times, 95)} ms`);
    await previews('auto');
    expect(percentile(times, 95)).toBeLessThan(MAX_KEY_MS);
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
