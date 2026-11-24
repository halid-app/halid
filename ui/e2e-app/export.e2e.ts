// Export end to end on the real app (§6.9, §10.6): keys, core, runner,
// files. On the 36-frame fixture: the accepted frames exported and checked on
// disk (their names, the offers' counts, 16-bit TIFFs with their profile, no
// skipped frame), a second export keeping both, a cancel partway leaving
// whole files and no temporary ones, the question when quitting while it
// exports (from macOS's Dock too), and the folder offered once it's done.
import { browser, expect } from '@wdio/globals';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { dispatch, importRoll, press, text, tiffInfo, toLibrary } from './app';
import { slow } from './slow';

const files = (dir: string) => (fs.existsSync(dir) ? fs.readdirSync(dir).sort() : []);
/** The files finished in it: each is written as a hidden temporary file first, then renamed. */
const exported = (dir: string) => files(dir).filter((f) => !f.startsWith('.'));

/** Ctrl E, and the dialog once the engine has planned it. */
async function openExport() {
  await press('Ctrl+KeyE');
  await browser.$('[data-screen-label="Export dialog"]').waitForExist();
  return text('[data-screen-label="Export dialog"]');
}

/** The finished export's toast, then dismissed. */
async function finished() {
  const toast = browser.$('[data-component="ExportToast"]');
  await toast.waitForExist({ timeout: 60_000 });
  const said = await toast.getText();
  await toast.$('button=Dismiss').click();
  return said;
}

describe('export, end to end', function () {
  // An import and its analysis: past mocha's two minutes on a runner that draws in software.
  this.timeout(10 * 60_000);

  let out = '';
  let roll = '';

  before(async () => {
    // Shot last, so it's first in the library.
    const imported = await importRoll('Export', '2026-09-04');
    out = path.join(imported.folder, 'export');
    roll = imported.roll;
    const scan = imported.scan;
    // Analysed: until then the plan says so, and nothing exports.
    await browser.waitUntil(
      async () => {
        const r = await dispatch({ type: 'planExport', scan, variant: 'default', scope: { type: 'roll' } });
        return r.type === 'exportPlan' && r.plan.blocked === null;
      },
      { timeout: 60_000, interval: 250, timeoutMsg: 'the roll was never analysed' },
    );
    await press('KeyO');
    await expect(browser.$('[data-component="ReviewGrid"]')).toBeExisting();
    // Review accepts in place: frames 1–3 accepted, frame 4 skipped.
    await press('Enter', 'ArrowRight', 'Enter', 'ArrowRight', 'Enter', 'ArrowRight', 'KeyX');
    await expect(browser.$('[data-component="ScanHeader"]')).toHaveText(expect.stringContaining('3/36 accepted'));
  });

  after(async () => {
    // The persistence test picks the first roll: take this one out, from the library, as a user would.
    await dispatch({ type: 'cancelAll' });
    await toLibrary();
    if (roll) await dispatch({ type: 'removeFromLibrary', target: { type: 'roll', roll }, apply: true });
  });

  it('exports the accepted frames, named by the template, as 16-bit TIFFs with their profile', async () => {
    const dialog = await openExport();
    expect(dialog).toContain('Export 3 accepted');
    expect(dialog).toContain('Export all 36');
    expect(dialog).toContain('Skipped: 4 · only “Export all” includes them');
    expect(dialog).toContain('dsc_0001.tif, dsc_0002.tif, …');
    await press('Enter');
    expect(await finished()).toContain('3 frames exported');
    expect(files(out)).toEqual(['dsc_0001.tif', 'dsc_0002.tif', 'dsc_0003.tif']);
    for (const f of files(out)) {
      const t = tiffInfo(path.join(out, f));
      expect([t.bits, t.samples]).toEqual([16, 3]);
      expect(t.icc).toBeGreaterThan(0);
      expect(t.width! * t.height!).toBeGreaterThan(100_000);
      expect(t.bytes).toBeGreaterThan(t.width! * t.height!);
    }
  });

  it('keeps both when the files are there (_2)', async () => {
    await openExport();
    await press('Enter');
    const toast = await finished();
    expect(toast).toContain('3 frames exported');
    expect(toast).toContain('3 kept both (_2)');
    expect(files(out)).toEqual([
      'dsc_0001.tif',
      'dsc_0001_2.tif',
      'dsc_0002.tif',
      'dsc_0002_2.tif',
      'dsc_0003.tif',
      'dsc_0003_2.tif',
    ]);
  });

  it('a cancel partway keeps the frames written, whole, and leaves no temporary file', async () => {
    const before = files(out);
    await openExport();
    // Export all, and cancel it from the queue once its first file is finished.
    await press('KeyA');
    await browser.waitUntil(() => exported(out).length > before.length, {
      interval: 5,
      timeoutMsg: 'nothing was written',
    });
    await press('Ctrl+KeyJ', 'Backspace');
    const job = browser.$('[data-component="ExportJob"]');
    await expect(job).toHaveText(expect.stringContaining('CANCELLED'));
    const note = /Cancelled at (\d+)\/36 · the (\d+) frames? already written stay/.exec(await job.getText());
    expect(note).not.toBeNull();
    const written = Number(note![2]);
    expect(written).toBeLessThan(36);
    // Nothing runs on: the folder holds what was written, and nothing else.
    await browser.pause(slow(1_000));
    const now = files(out);
    expect(now.filter((f) => !f.endsWith('.tif') || f.startsWith('.'))).toEqual([]);
    expect(now.length - before.length).toBe(written);
    for (const f of now) expect(tiffInfo(path.join(out, f)).bits).toBe(16);
    await press('KeyC', 'Escape');
  });

  it('asks before quitting while it exports, and Esc keeps exporting', async () => {
    // Three exports queued: still exporting when Ctrl Q comes.
    for (let i = 0; i < 3; i++) {
      await openExport();
      await press('KeyA');
    }
    await expect(browser.$('[data-component="ExportIndicator"]')).toHaveText(expect.stringContaining('EXPORTING'));
    await press('Ctrl+KeyQ');
    const quit = browser.$('[data-component="QuitWhileExporting"]');
    await expect(quit).toHaveText(expect.stringContaining('Quit while exporting?'));
    await expect(quit).toHaveText(expect.stringMatching(/stops at \d+ of 36/));
    await press('Escape');
    await expect(quit).not.toBeExisting();
    await dispatch({ type: 'cancelAll' });
  });

  // The Dock's Quit, logging out and AppleScript's `quit` don't go through the
  // app's menu: they reach it as a quit Apple Event, which AppKit turns into
  // `terminate:`. Sent here as they send it.
  (process.platform === 'darwin' ? it : it.skip)('asks too when quit from outside, as from the Dock', async () => {
    for (let i = 0; i < 3; i++) {
      await openExport();
      await press('KeyA');
    }
    await expect(browser.$('[data-component="ExportIndicator"]')).toHaveText(expect.stringContaining('EXPORTING'));
    const app = execFileSync('pgrep', ['-f', `^${process.env.FC_E2E_APP}`])
      .toString()
      .split('\n')[0];
    const terminate = `ObjC.import('AppKit'); $.NSRunningApplication.runningApplicationWithProcessIdentifier(${app}).terminate`;
    execFileSync('osascript', ['-l', 'JavaScript', '-e', terminate]);
    const quit = browser.$('[data-component="QuitWhileExporting"]');
    await expect(quit).toHaveText(expect.stringContaining('Quit while exporting?'));
    await press('Escape');
    await expect(quit).not.toBeExisting();
    await dispatch({ type: 'cancelAll' });
  });

  it('offers the folder of a finished export', async () => {
    await openExport();
    await press('Enter');
    await finished();
    await press('Ctrl+KeyJ');
    await expect(browser.$('[data-component="ExportQueue"]')).toHaveText(
      expect.stringMatching(/Show in (Finder|folder)/),
    );
    await press('KeyC', 'Escape');
  });
});
