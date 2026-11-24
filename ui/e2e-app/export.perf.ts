// NFR-PERF-05 and FR-EXP-05 on the real app: a roll exported whole at full
// resolution (16-bit TIFF, the default settings), timed from the key to the
// finished export's toast; then Edit's keys while a second export runs, each
// timed from the key event to its tile, and to its detail, on screen (the
// CPU's previews, as NFR-PERF-01 and -02 are measured). Report-only, like
// the benchmarks: the numbers go in docs/performance.md.
import { browser, expect } from '@wdio/globals';
import type { ImportTarget } from '../src/backend/contract.gen';
import { dispatch, percentile, press, toLibrary, waitForExportable } from './app';

/** A step on the active frame: until its new tile, and its new detail, are on screen. */
const step = (code: string) =>
  browser.executeAsync((code: string, done: (ms: { tile: number; detail: number }) => void) => {
    const table = document.querySelector('[data-component="LightTable"]')!;
    const imgs = (size: string) => [...table.querySelectorAll('img')].filter((im) => im.src.includes(`size=${size}`));
    const before = new Set(
      imgs('tile')
        .concat(imgs('detail'))
        .map((im) => im.src),
    );
    const loaded = (size: string) => imgs(size).some((im) => !before.has(im.src) && im.complete && im.naturalWidth > 0);
    const t = performance.now();
    let tile = 0;
    // Events, not a timer: a window that isn't in front gets its timers slowed.
    const check = () => {
      if (!tile && loaded('tile')) tile = performance.now() - t;
      if (!loaded('detail')) return;
      observer.disconnect();
      table.removeEventListener('load', check, true);
      clearTimeout(timer);
      const detail = performance.now() - t;
      done({ tile: tile || detail, detail });
    };
    const observer = new MutationObserver(check);
    observer.observe(table, { subtree: true, childList: true, attributes: true, attributeFilter: ['src'] });
    table.addEventListener('load', check, true);
    // A key that changed nothing fails the run, not hangs it.
    const timer = setTimeout(() => {
      observer.disconnect();
      done({ tile: NaN, detail: NaN });
    }, 10_000);
    const target = document.activeElement ?? document.body;
    for (const type of ['keydown', 'keyup'])
      target.dispatchEvent(
        new KeyboardEvent(type, { key: code.slice(3).toLowerCase(), code, bubbles: true, cancelable: true }),
      );
  }, code);

/** Ctrl E, then A once the dialog shows: the plan comes from the engine. */
async function exportAll() {
  await press('Ctrl+KeyE');
  await browser.$('[data-screen-label="Export dialog"]').waitForExist();
  await press('KeyA');
}

const exporting = () =>
  browser.execute(
    () => document.querySelector('[data-component="ExportIndicator"]')?.textContent?.startsWith('EXPORTING') ?? false,
  );

function report(name: string, times: number[]) {
  console.log(
    `${name.padEnd(28)} p50 ${percentile(times, 50).toFixed(1)} ms, p95 ${percentile(times, 95).toFixed(1)} ms, max ${Math.max(...times).toFixed(1)} ms (${times.length})`,
  );
}

describe('exporting a roll (NFR-PERF-05, FR-EXP-05)', function () {
  this.timeout(30 * 60_000);

  before(async () => {
    const meta = {
      id: '',
      name: 'Export perf',
      stock: null,
      format: '35mm',
      shot: { start: '2026-09-06' },
      camera: '',
      lens: '',
      notes: '',
    };
    const target = { type: 'newRoll', meta } as ImportTarget;
    const imported = await dispatch({
      type: 'importScan',
      path: process.env.FC_PERF_ROLL!,
      target,
      setup: null,
      recipe: null,
      scanDate: null,
      settings: null,
    });
    if (imported.type !== 'imported') throw new Error(`not imported: ${JSON.stringify(imported)}`);
    await waitForExportable(imported.scan, 5 * 60_000);
    await toLibrary();
    await press('KeyO');
    await expect(browser.$('[data-component="ReviewGrid"]')).toBeExisting();
    await press('KeyZ');
    for (let i = 0; i < 6; i++) await press('ArrowRight'); // frame 7
    await dispatch({ type: 'setPreference', control: 'previewRendering', op: { type: 'set', value: 'cpu' } });
    // Every frame rendered after the analysis: nothing else in the queue.
    await browser.pause(15_000);
  });

  it('exports the roll at full resolution', async () => {
    const t = Date.now();
    await exportAll();
    await browser.$('[data-component="ExportToast"]').waitForExist({ timeout: 10 * 60_000, interval: 20 });
    const total = Date.now() - t;
    const toast = await browser.$('[data-component="ExportToast"]').getText();
    console.log(`export, 36 frames: ${(total / 1000).toFixed(2)} s, ${(total / 36 / 1000).toFixed(2)} s a frame`);
    expect(toast).toContain('36 frames exported');
  });

  it('keeps Edit’s keys quick while it exports', async () => {
    await exportAll();
    await browser.waitUntil(exporting, { interval: 20 });
    const tile: number[] = [];
    const detail: number[] = [];
    for (let i = 0; await exporting(); i++) {
      const t = await step(i % 2 ? 'KeyS' : 'KeyW');
      tile.push(t.tile);
      detail.push(t.detail);
      // A person's pace: about eight keys a second.
      await browser.pause(120);
    }
    expect(detail.every((t) => t > 0)).toBe(true);
    report('while exporting: step → tile', tile);
    report('while exporting: step → detail', detail);
    expect(tile.length).toBeGreaterThan(5);
  });
});
