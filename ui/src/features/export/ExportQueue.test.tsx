// The export dialog, the queue and its progress (§6.9, §10.6) on the rendered app and the mock, which writes frames one by one.
import { act, render } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { App } from '../../App';
import { EXPORT_MS, recorded, requestQuit } from '../../backend/mock';
import { REVEAL } from '../../domain/exportJobs';
import { useData } from '../../store/data';
import { d, press, s, settle } from '../../test/edit';

const text = (component: string) => document.querySelector(`[data-component="${component}"]`)?.textContent ?? null;
const button = (label: string) =>
  [...document.querySelectorAll('button')].find((b) => b.textContent?.startsWith(label)) as HTMLButtonElement;
const click = async (label: string) => {
  act(() => button(label).click());
  await settle();
};
const set = async (control: Parameters<ReturnType<typeof s>['setPreference']>[0], value: string) => {
  await act(() => s().setPreference(control, { type: 'set', value }));
  await settle();
};

/** CineStill in Review, on frame 16: 1–15 accepted but 3 (skipped). */
async function review() {
  await s().openScan('cs', 15);
  render(<App />);
  await settle();
}

const CINESTILL = '/Users/eva/Scans/2026-09 cinestill/export';

afterEach(() => vi.useRealTimers());

describe('the export dialog (v7)', () => {
  it('shows the settings in one line, and S opens them; the plan follows a change', async () => {
    await review();
    await press('Ctrl+KeyE');
    expect(text('ExportSettingsLine')).toContain('TIFF 16-bit · Adobe RGB · full size');
    expect(document.querySelector('[data-component="TemplateField"]')).toBeNull();
    await press('KeyS');
    expect(text('Dialog')).toContain('Your settings — every export, from any roll, uses them.');
    expect(document.querySelector('[data-component="TemplateField"]')).not.toBeNull();
    await set('exportFormat', 'jpeg');
    expect(text('ExportSettingsLine')).toContain('JPEG 92 · Adobe RGB · full size');
    expect(text('ExportTarget')).toContain('dsc_0001.jpg, dsc_0002.jpg, …');
    // Remembered.
    await press('Escape');
    await press('Ctrl+KeyE');
    expect(document.querySelector('[data-component="TemplateField"]')).not.toBeNull();
  });

  it('offers the accepted frames, those not skipped, and all 36 with the skipped ones (#137)', async () => {
    await review();
    await press('Ctrl+KeyE');
    expect(text('Dialog')).toContain('Export 14 accepted↵');
    expect(text('Dialog')).toContain('Export 35 not skippedN');
    expect(text('Dialog')).toContain('Export all 36A');
    expect(text('Dialog')).toContain('Skipped: 3 · only “Export all” includes them');
  });

  it('says where the files go, and what the first are called', async () => {
    await review();
    await press('Ctrl+KeyE');
    expect(text('ExportTarget')).toContain(`→ ${CINESTILL}/`);
    expect(text('ExportTarget')).toContain('dsc_0001.tif, dsc_0002.tif, …');
    expect(document.querySelector('[data-component="ExportTarget"] [title^="14 files"]')).not.toBeNull();
  });

  it('F switches between the whole roll and the frame on show', async () => {
    await review();
    await press('Ctrl+KeyE');
    expect(s().exportPlan?.scope).toEqual({ type: 'roll' });
    await press('KeyF');
    expect(s().exportPlan?.scope.type).toBe('frame');
    expect(text('Dialog')).toContain('Frame 16 · CORRECTED');
    expect(text('Dialog')).toContain('Exports with the current settings.');
    expect(text('ExportTarget')).toContain('dsc_0016.tif');
    await press('KeyF');
    expect(s().exportPlan?.scope).toEqual({ type: 'roll' });
  });

  it('a read-only scan folder: ↵ chooses another, and the export can start', async () => {
    // Harbour's scan is on a read-only drive.
    s().openRoll('hp2');
    render(<App />);
    await press('Ctrl+KeyE');
    expect(text('ExportBlocked')).toContain('later exports go there too, from any roll');
    expect(button('Choose a folder…↵')).toBeDefined();
    expect((document.getElementById('dlg-export') as HTMLButtonElement).disabled).toBe(true);
    // A and N export nothing while it can't start.
    await press('KeyA');
    expect(d().preferenceValues.exportDestination).toBe('beside');
    await press('Enter');
    expect(d().preferenceValues.exportDestination).toBe('folder');
    expect(s().toastMsg).toBe(
      'Every export goes to …/Pictures/film now, from any roll · to export beside the RAW files again, choose “Beside the RAW files” in the settings (S)',
    );
    expect(s().exportPlan).toMatchObject({ blocked: null, destination: '/Users/eva/Pictures/film' });
    expect(text('ExportBlocked')).toBeNull();
  });

  it('a broken file name: no names, and the button opens the field', async () => {
    await review();
    await set('exportTemplate', '{rol}');
    await press('Ctrl+KeyE');
    expect(text('ExportBlocked')).toContain('The file name has an error: Unknown token {rol} — did you mean {roll}?');
    expect(text('ExportTarget')).toContain('no file names until the template is fixed');
    await press('Enter');
    expect(s().exportSettingsOpen).toBe(true);
    expect(text('TemplateError')).toContain('NAME ERROR');
    expect(d().exports).toEqual([]);
  });
});

describe('the export queue (v7)', () => {
  it('shows its progress at the end of the key-hint line, and a toast when it ends', async () => {
    vi.useFakeTimers();
    await review();
    await press('Ctrl+KeyE');
    await press('Enter');
    expect(text('ExportIndicator')).toMatch(/^EXPORTING\d+\/14/);
    expect(text('ReviewBar')).toMatch(/EXPORTING \d+\/14/);
    await vi.advanceTimersByTimeAsync(EXPORT_MS * 16);
    await settle();
    expect(text('ExportIndicator')).toContain('EXPORTS1 finished');
    expect(text('ReviewBar')).not.toContain('EXPORTING');
    // Frames 1 and 2 were there already: kept both.
    expect(text('ExportToast')).toContain('14 frames exported → …/2026-09 cinestill/export');
    expect(text('ExportToast')).toContain('2 kept both (_2)');
    await click(REVEAL);
    expect(recorded.revealed.at(-1)).toBe(CINESTILL);
    expect(text('ExportToast')).toBeNull();
  });

  it('the toast goes after 9 s', async () => {
    vi.useFakeTimers();
    await review();
    await press('Ctrl+KeyE');
    await press('Enter');
    await vi.advanceTimersByTimeAsync(EXPORT_MS * 16);
    await settle();
    expect(text('ExportToast')).not.toBeNull();
    await vi.advanceTimersByTimeAsync(9000);
    await settle();
    expect(text('ExportToast')).toBeNull();
  });

  it('finished behind another window, the toast waits until Halid is in front again', async () => {
    vi.useFakeTimers();
    await review();
    await press('Ctrl+KeyE');
    await press('Enter');
    const inFront = vi.spyOn(document, 'hasFocus').mockReturnValue(false);
    await vi.advanceTimersByTimeAsync(EXPORT_MS * 16);
    await vi.advanceTimersByTimeAsync(20_000);
    await settle();
    expect(text('ExportToast')).not.toBeNull();
    inFront.mockReturnValue(true);
    act(() => window.dispatchEvent(new Event('focus')));
    await vi.advanceTimersByTimeAsync(8000);
    expect(text('ExportToast')).not.toBeNull();
    await vi.advanceTimersByTimeAsync(1000);
    await settle();
    expect(text('ExportToast')).toBeNull();
    inFront.mockRestore();
  });

  it('Ctrl J opens it: j k choose, ⌫ cancels, C clears the finished', async () => {
    vi.useFakeTimers();
    await review();
    await press('Ctrl+KeyE');
    await press('KeyA');
    await press('Ctrl+KeyE');
    await press('Enter');
    await press('Ctrl+KeyJ');
    expect(s().overlay).toBe('queue');
    const panel = () => text('ExportQueue')!;
    expect(panel()).toContain('j k choose');
    expect(panel()).toContain('1 exporting · 1 waiting');
    expect(panel()).toContain('EXPORTING');
    expect(panel()).toContain('WAITING · 1');
    expect(panel()).toContain('Waits its turn · 14 frames');
    expect(panel()).toMatch(/writing dsc_\d{4}\.tif · frame \d+/);
    expect(panel()).toContain('TIFF 16-bit · Adobe RGB · full size · 36 frames · if it exists: keep both');
    // The waiting one: dropped, nothing written.
    await press('KeyJ');
    await press('Backspace');
    expect(s().toastMsg).toBe('Removed CineStill 400D · Sep 2026 from the queue — nothing was written');
    // The running one: a second press stops it, and what's written stays.
    await press('KeyK');
    await vi.advanceTimersByTimeAsync(EXPORT_MS * 3);
    await press('Backspace');
    expect(d().exports[0].state.type).toBe('running');
    expect(panel()).toContain('Stop it? Press again');
    await press('Backspace');
    expect(s().toastMsg).toMatch(
      /^Export cancelled · the \d+ frames already written stay in …\/2026-09 cinestill\/export$/,
    );
    expect(d().exports.map((j) => j.state.type)).toEqual(['cancelled', 'cancelled']);
    expect(panel()).toContain('CANCELLED');
    expect(panel()).toMatch(/Cancelled at \d+\/36 · the \d+ frames already written stay/);
    expect(panel()).toContain('Cancelled before it started · nothing was written');
    // What the cancelled one didn't write: the same names and settings, in a job of its own.
    expect(panel()).toMatch(/Export the \d+ not written/);
    const left = d().exports.find((j) => j.started)!.retry;
    await press('KeyJ');
    await press('KeyR');
    expect(d().exports[0]).toMatchObject({ state: { type: 'running' }, total: left });
    expect(d().exports.find((j) => j.started && j.state.type === 'cancelled')!.retry).toBe(0);
    await press('Backspace');
    await press('Backspace');
    await press('KeyC');
    expect(d().exports).toEqual([]);
    expect(panel()).toContain('No exports.');
    await press('Escape');
    expect(s().overlay).toBe(null);
    expect(text('ExportIndicator')).toBeNull();
  });

  it('names the keys that choose a job as the key map has them, rebound too (FR-KEY-06)', async () => {
    useData.setState({ keymap: [{ preset: 'letters', scope: 'dialog.queue', command: 'queue.next', keys: ['N'] }] });
    await review();
    await press('Ctrl+KeyJ');
    expect(text('ExportQueue')).toContain('N k choose');
  });

  it('a frame that fails leaves the others; Show what failed opens the queue on it', async () => {
    vi.useFakeTimers();
    await review();
    await press('Ctrl+KeyE');
    await press('KeyA');
    await vi.advanceTimersByTimeAsync(EXPORT_MS * 40);
    await settle();
    expect(text('ExportToast')).toContain('35 of 36 exported · 1 failed → …/2026-09 cinestill/export');
    expect(text('ExportToast')).toContain('frame 22: the disk is full');
    expect(text('ExportIndicator')).toContain('1 finished · 1 frame failed');
    expect(text('ExportToast')).toContain('Export the frame not written');
    await click('Show what failed');
    expect(s().overlay).toBe('queue');
    expect(text('ExportJob')).toContain('DONE · 1 FAILED');
    expect(text('ExportJob')).toContain('35 of 36 written · 2 kept both (_2)');
    expect(text('FailedFrames')).toBe('FRAME 22dsc_0022.tif — the disk is full');
    await press('Enter');
    expect(recorded.revealed.at(-1)).toBe(CINESTILL);
    await press('KeyR');
    expect(d().exports[0]).toMatchObject({ total: 1, title: { destination: CINESTILL } });
  });

  it('quitting while it exports asks first: Esc keeps exporting, ↵ cancels and quits', async () => {
    vi.useFakeTimers();
    await review();
    await press('Ctrl+KeyE');
    await press('KeyA');
    const before = recorded.quits.length;
    act(() => requestQuit());
    await settle();
    expect(s().overlay).toBe('quit');
    expect(text('QuitWhileExporting')).toMatch(/The export of CineStill 400D · Sep 2026 · Scan 1 stops at \d+ of 36/);
    expect(text('QuitWhileExporting')).toContain(`${CINESTILL}/`);
    await press('Escape');
    expect(s().overlay).toBe(null);
    expect(recorded.quits.length).toBe(before);
    await press('Ctrl+KeyQ');
    expect(s().overlay).toBe('quit');
    await press('Enter');
    expect(d().exports.map((j) => j.state.type)).toEqual(['cancelled']);
    expect(recorded.quits.length).toBe(before + 1);
  });

  it('quits at once when nothing exports', async () => {
    await review();
    const before = recorded.quits.length;
    await press('Ctrl+KeyQ');
    expect(s().overlay).toBe(null);
    expect(recorded.quits.length).toBe(before + 1);
  });
});
