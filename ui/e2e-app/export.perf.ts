// NFR-PERF-05 and FR-EXP-05 on the real app, report-only (docs/performance.md).
import { browser, expect } from '@wdio/globals';
import type { ImportTarget } from '../src/backend/contract.gen';
import { dispatch, percentile, press, timedInEdit, toLibrary, waitForExportable } from './app';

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
    const shown: number[] = [];
    for (let i = 0; await exporting(); i++) {
      shown.push(await timedInEdit([i % 2 ? 'KeyS' : 'KeyW'], 'cpu'));
      // A person's pace: about eight keys a second.
      await browser.pause(120);
    }
    expect(shown.every((t) => t > 0)).toBe(true);
    report('while exporting: step → shown', shown);
    expect(shown.length).toBeGreaterThan(5);
  });
});
