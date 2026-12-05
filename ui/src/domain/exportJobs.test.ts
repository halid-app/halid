import { describe, expect, it } from 'vitest';
import type { JobView } from '../backend/contract.gen';
import {
  finishedToast,
  indicator,
  jobNote,
  jobSettings,
  jobTag,
  quitText,
  settingsLine,
  stoppedExportsText,
  tailPath,
} from './exportJobs';

const job = (over: Partial<JobView> = {}): JobView => ({
  job: 1,
  title: {
    roll: 'pt',
    rollName: 'Portra 400 · Aug 2026',
    scanNumber: 2,
    variantName: 'neutral',
    destination: '/Users/eva/Scans/2026-08 portra/scan-2/export',
    settings: {
      format: 'tiff16',
      compression: 'deflate',
      quality: 92,
      space: 'adobergb',
      size: 'full',
      longEdge: 3000,
      metadata: true,
      destination: 'beside',
      folder: null,
      template: '{original}',
      ifExists: 'keepBoth',
    },
    greyscale: false,
  },
  state: { type: 'done' },
  started: true,
  total: 36,
  finished: 36,
  writing: [],
  written: 36,
  keptBoth: 0,
  replaced: 0,
  skipped: 0,
  cancelled: 0,
  failed: [],
  retry: 0,
  ...over,
});

describe('the export queue’s words', () => {
  it('says the settings as v7 does', () => {
    const s = job().title.settings;
    expect(settingsLine(s, false)).toBe('TIFF 16-bit · Adobe RGB · full size');
    expect(settingsLine({ ...s, compression: 'none' }, true)).toBe(
      'TIFF 16-bit · uncompressed · Adobe RGB · full size · greyscale',
    );
    expect(settingsLine({ ...s, format: 'jpeg', quality: 85, space: 'srgb', size: 'longEdge' }, false)).toBe(
      'JPEG 85 · sRGB · 3000 px',
    );
    expect(settingsLine({ ...s, metadata: false }, false)).toBe('TIFF 16-bit · Adobe RGB · full size · no metadata');
    expect(jobSettings(job({ total: 1 }))).toBe(
      'TIFF 16-bit · Adobe RGB · full size · 1 frame · if it exists: keep both',
    );
  });

  it('a finished job: what was written, and what happened to the files there', () => {
    const j = job({ written: 33, replaced: 2, skipped: 3 });
    expect(jobNote(j)).toBe('33 of 36 written · 3 skipped (already there) · 2 replaced');
    expect(finishedToast(job({ total: 1, finished: 1, written: 1 })).title).toBe('1 frame exported → …/scan-2/export');
    const failed = job({
      written: 34,
      failed: [1, 2, 3].map((n) => ({
        number: n,
        name: `${n}.tif`,
        reason: { type: 'notWritten' as const, problem: 'diskFull' as const },
      })),
    });
    expect(finishedToast(failed)).toEqual({
      title: '34 of 36 exported · 3 failed → …/scan-2/export',
      extra: ['frame 1: the disk is full', 'frame 2: the disk is full'],
    });
    expect(jobTag(failed)).toEqual({ text: 'DONE · 3 FAILED', look: 'failed' });
  });

  it('a cancelled job: what it got to, if it started', () => {
    const cancelled = (over: Partial<JobView>) => job({ state: { type: 'cancelled' }, written: 0, ...over });
    expect(jobNote(cancelled({ finished: 36, cancelled: 31, written: 5 }))).toBe(
      'Cancelled at 5/36 · the 5 frames already written stay',
    );
    expect(jobNote(cancelled({ finished: 36, cancelled: 36 }))).toBe('Cancelled at 0/36 · nothing was written');
    expect(jobNote(cancelled({ started: false, finished: 36, cancelled: 36 }))).toBe(
      'Cancelled before it started · nothing was written',
    );
  });

  it('the indicator: running, only waiting, or what finished', () => {
    expect(indicator([])).toBeNull();
    const running = job({ state: { type: 'running' }, finished: 12, written: 12 });
    const waiting = job({ job: 2, state: { type: 'waiting', place: 1 }, finished: 0, written: 0 });
    expect(indicator([running, waiting])).toEqual({
      label: 'EXPORTING',
      count: '12/36',
      progress: 1 / 3,
      more: '+1 waiting',
    });
    expect(indicator([waiting])).toEqual({ label: 'EXPORT WAITING', count: '', progress: null, more: '' });
    const gone = { type: 'rawGone' as const, file: 'A.NEF' };
    const failed = (number: number) => ({ number, name: `${number}.tif`, reason: gone });
    expect(indicator([job(), job({ failed: [failed(4), failed(5), failed(6)] })])?.count).toBe(
      '2 finished · 3 frames failed',
    );
  });

  it('quitting: what stops, where the written frames stay, what is dropped', () => {
    const running = job({ state: { type: 'running' }, finished: 12, written: 12 });
    const waiting = (place: number) =>
      job({ job: place + 1, state: { type: 'waiting', place }, finished: 0, written: 0 });
    expect(quitText([running, waiting(1), waiting(2)])).toEqual({
      text: 'The export of Portra 400 · Aug 2026 · Scan 2 stops at 12 of 36. The 12 frames already written stay in:',
      destination: '/Users/eva/Scans/2026-08 portra/scan-2/export/',
      dropped: '2 waiting exports are dropped too.',
    });
    expect(quitText([waiting(1)]).destination).toBeNull();
  });

  it('the engine stopped: the export goes on until Halid quits, those waiting never start (#587)', () => {
    const running = job({ state: { type: 'running' }, finished: 12, written: 12 });
    const waiting = (place: number) =>
      job({ job: place + 1, state: { type: 'waiting', place }, finished: 0, written: 0 });
    expect(stoppedExportsText([job(), running, waiting(1), waiting(2)])).toEqual([
      'The export of Portra 400 · Aug 2026 · Scan 2 had written 12 of 36 frames when Halid stopped. It goes on until you quit, which stops it: the frames written stay, each one whole, in …/scan-2/export. To write the rest, export it again with “If a file exists: Skip”.',
      '2 waiting exports won’t start: export them again.',
    ]);
    expect(stoppedExportsText([job()])).toEqual([]);
  });

  it('cuts a path to its last two folders', () => {
    expect(tailPath('/a/b/c/d')).toBe('…/c/d');
    expect(tailPath('/a/b')).toBe('/a/b');
    expect(tailPath('C:\\Users\\eva\\export')).toBe('…/eva/export');
  });
});
