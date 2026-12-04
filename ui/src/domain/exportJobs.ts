// The export queue's words (§10.6); its rules are the core's.
import type { ExportFailure, ExportSettings, JobView } from '../backend/contract.gen';
import { choiceLabel, CONTROLS } from './controls';
import { fileProblemText } from './problems';
import { middleCut } from './template';

/** The file manager's name: "Show in Finder" on a Mac, "Show in folder" elsewhere. */
export const REVEAL =
  typeof navigator !== 'undefined' && /Mac|darwin/i.test(navigator.userAgent) ? 'Show in Finder' : 'Show in folder';

/** The settings an export uses, in one line: "TIFF 16-bit · Adobe RGB · full size · greyscale", and "no metadata" when it's left out. */
export function settingsLine(s: ExportSettings, greyscale: boolean): string {
  const format =
    s.format === 'jpeg'
      ? `JPEG ${s.quality}`
      : `${choiceLabel('exportFormat', s.format) ?? s.format}${s.compression === 'none' ? ' · uncompressed' : ''}`;
  const size = s.size === 'longEdge' ? `${s.longEdge} px` : 'full size';
  return [
    format,
    choiceLabel('exportSpace', s.space) ?? s.space,
    size,
    ...(greyscale ? ['greyscale'] : []),
    ...(s.metadata ? [] : ['no metadata']),
  ].join(' · ');
}

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** The last two folders of a path: "…/scan-2/export". */
export function tailPath(path: string): string {
  const parts = path.split(/[/\\]/).filter(Boolean);
  return parts.length > 2 ? `…/${parts.slice(-2).join('/')}` : path;
}

/** Frames that ran to an outcome: written, skipped or failed; not cancelled. */
const ran = (j: JobView) => j.finished - j.cancelled;

export const isActive = (j: JobView) => j.state.type === 'running' || j.state.type === 'waiting';
export const isFinished = (j: JobView) => !isActive(j);
/** Whether its folder has something of it to show. */
export const canReveal = (j: JobView) => j.state.type === 'done' || (j.state.type === 'cancelled' && j.written > 0);

/** "Portra 400 · Aug 2026 · Scan 2 · default" */
export const jobName = (j: JobView) => `${j.title.rollName} · Scan ${j.title.scanNumber} · ${j.title.variantName}`;

export type TagLook = 'running' | 'waiting' | 'done' | 'failed' | 'cancelled';

/** The job's state tag: EXPORTING, WAITING · 2, DONE, DONE · 1 FAILED, CANCELLED. */
export function jobTag(j: JobView): { text: string; look: TagLook } {
  switch (j.state.type) {
    case 'running':
      return { text: 'EXPORTING', look: 'running' };
    case 'waiting':
      return { text: `WAITING · ${j.state.place}`, look: 'waiting' };
    case 'cancelled':
      return { text: 'CANCELLED', look: 'cancelled' };
    case 'done':
      return j.failed.length
        ? { text: `DONE · ${j.failed.length} FAILED`, look: 'failed' }
        : { text: 'DONE', look: 'done' };
  }
}

/** Its settings, as taken when it started: "TIFF 16-bit · Adobe RGB · full size · 36 frames · if it exists: keep both". */
export const jobSettings = (j: JobView) =>
  [
    settingsLine(j.title.settings, j.title.greyscale),
    plural(j.total, 'frame'),
    `if it exists: ${(choiceLabel('exportIfExists', j.title.settings.ifExists) ?? j.title.settings.ifExists).toLowerCase()}`,
  ].join(' · ');

/** What happened to the files that were there: "2 kept both (_2)", "3 skipped (already there)", "1 replaced". */
function placedNotes(j: JobView): string[] {
  return [
    ...(j.keptBoth ? [`${j.keptBoth} kept both (_2)`] : []),
    ...(j.skipped ? [`${j.skipped} skipped (already there)`] : []),
    ...(j.replaced ? [`${j.replaced} replaced`] : []),
  ];
}

/** "writing dsc_0751.tif · frame 16" */
export const writingText = (j: JobView) => {
  const w = j.writing[0];
  return w ? `writing ${w.name} · frame ${w.number}` : '';
};

/** A finished job's line: "34 of 36 written · 2 kept both (_2)", or how a cancel left it. */
export function jobNote(j: JobView): string {
  if (j.state.type === 'done') return [`${j.written} of ${j.total} written`, ...placedNotes(j)].join(' · ');
  if (j.state.type === 'cancelled') {
    if (ran(j)) return `Cancelled at ${ran(j)}/${j.total} · the ${plural(j.written, 'frame')} already written stay`;
    // Stopped during its first frame, whose temporary file is removed: it started all the same.
    return j.started
      ? `Cancelled at 0/${j.total} · nothing was written`
      : 'Cancelled before it started · nothing was written';
  }
  return '';
}

/** Why a frame couldn't be exported (NFR-REL-03): what the system said is in the log. */
function failureText(f: ExportFailure): string {
  switch (f.type) {
    case 'rawGone':
      return `${f.file} is gone: its drive or folder isn’t there`;
    case 'unreadable':
      return `can’t read ${f.file}: ${fileProblemText(f.problem)}`;
    case 'notWritten':
      return fileProblemText(f.problem);
    case 'internal':
      return 'something went wrong in Halid — the log says what';
  }
}

/** A failed frame: "FRAME 22", "dsc_0022.tif — the disk is full". */
export const failedLine = (f: JobView['failed'][number]) => ({
  frame: `FRAME ${f.number}`,
  text: `${f.name} — ${failureText(f.reason)}`,
});

/** The panel's header: "1 exporting · 1 waiting · 2 finished". */
export function queueSummary(jobs: readonly JobView[]): string {
  const running = jobs.filter((j) => j.state.type === 'running').length;
  const waiting = jobs.filter((j) => j.state.type === 'waiting').length;
  const finished = jobs.filter(isFinished).length;
  return [
    running ? `${running} exporting` : '',
    waiting ? `${waiting} waiting` : '',
    finished ? `${finished} finished` : '',
  ]
    .filter(Boolean)
    .join(' · ');
}

/** The stopped page's word on the queue as the engine left it: the export being written goes on until Halid quits, and those waiting never start. */
export function stoppedExportsText(jobs: readonly JobView[]): string[] {
  const run = jobs.find((j) => j.state.type === 'running');
  const waiting = jobs.filter((j) => j.state.type === 'waiting').length;
  const { label, choices } = CONTROLS.exportIfExists;
  return [
    ...(run
      ? [
          `The export of ${run.title.rollName} · Scan ${run.title.scanNumber} had written ${run.written} of ${run.total} frames when Halid stopped. It goes on until you quit, which stops it: the frames written stay, each one whole, in ${tailPath(run.title.destination)}. To write the rest, export it again with “${label}: ${choices.skip}”.`,
        ]
      : []),
    ...(waiting
      ? [`${waiting} waiting export${waiting > 1 ? 's' : ''} won’t start: export ${waiting > 1 ? 'them' : 'it'} again.`]
      : []),
  ];
}

/** ExportIndicator: none without jobs. */
export interface Indicator {
  label: string;
  count: string;
  /** The running job's progress, 0–1. */
  progress: number | null;
  more: string;
}

export function indicator(jobs: readonly JobView[]): Indicator | null {
  if (!jobs.length) return null;
  const run = jobs.find((j) => j.state.type === 'running');
  const waiting = jobs.filter((j) => j.state.type === 'waiting').length;
  if (run)
    return {
      label: 'EXPORTING',
      count: `${run.finished}/${run.total}`,
      progress: run.total ? run.finished / run.total : 0,
      more: waiting ? `+${waiting} waiting` : '',
    };
  if (waiting) return { label: 'EXPORT WAITING', count: '', progress: null, more: '' };
  const finished = jobs.filter(isFinished);
  const failed = finished.reduce((n, j) => n + j.failed.length, 0);
  return {
    label: 'EXPORTS',
    // Jobs, then frames: each count names its unit.
    count: `${finished.length} finished${failed ? ` · ${plural(failed, 'frame')} failed` : ''}`,
    progress: null,
    more: '',
  };
}

/** Review's bottom bar while this roll exports: "EXPORTING 12/36", "EXPORT WAITING", and what, where. */
export function rollExporting(jobs: readonly JobView[], roll: string): { text: string; title: string } | null {
  const j = jobs.find((x) => x.title.roll === roll && isActive(x));
  if (!j) return null;
  return {
    text: j.state.type === 'running' ? `EXPORTING ${j.finished}/${j.total}` : 'EXPORT WAITING',
    title: `Scan ${j.title.scanNumber} · ${j.title.variantName} → ${j.title.destination}`,
  };
}

/** ExportToast for a finished job: its title, then how files were placed and the first two failures. */
export function finishedToast(j: JobView): { title: string; extra: string[] } {
  const to = ` → ${tailPath(j.title.destination)}`;
  const failed = j.failed.length;
  const title = failed
    ? `${j.written} of ${j.total} exported · ${failed} failed${to}`
    : `${plural(j.written, 'frame')} exported${to}`;
  const extra = [...placedNotes(j), ...j.failed.slice(0, 2).map((f) => `frame ${f.number}: ${failureText(f.reason)}`)];
  return { title, extra };
}

/** An export that has joined the queue, running at once or after the others; `queueKey` shows the queue. */
export const startedToast = (frames: number, destination: string, queued: boolean, queueKey: string) =>
  queued
    ? `Queued — waits its turn · ${plural(frames, 'frame')} · ${queueKey} shows the queue`
    : `Exporting ${plural(frames, 'frame')} → ${tailPath(destination)} · keep working · ${queueKey} shows progress`;

/** A finished job's frames not written: "Export the 3 not written". */
export const retryLabel = (j: JobView) =>
  j.retry === 1 ? 'Export the frame not written' : `Export the ${j.retry} not written`;

/** A folder chosen in place of the scan's: it stays the destination for every roll, until `beside` is chosen again. */
export const folderKeptToast = (folder: string, beside: string, settingsKey: string) =>
  `Every export goes to ${tailPath(folder)} now, from any roll · to export beside the RAW files again, choose “${beside}” in the settings (${settingsKey})`;

export const cancelledToast = (j: JobView) =>
  ran(j)
    ? `Export cancelled · the ${plural(j.written, 'frame')} already written stay in ${tailPath(j.title.destination)}`
    : `Removed ${j.title.rollName} from the queue — nothing was written`;

/** QuitWhileExporting: what stops, what stays, what's dropped. */
export function quitText(jobs: readonly JobView[]): { text: string; destination: string | null; dropped: string } {
  const run = jobs.find((j) => j.state.type === 'running');
  const waiting = jobs.filter((j) => j.state.type === 'waiting').length;
  if (!run)
    return { text: 'The waiting exports are dropped. Nothing has been written yet.', destination: null, dropped: '' };
  return {
    text: `The export of ${run.title.rollName} · Scan ${run.title.scanNumber} stops at ${run.finished} of ${run.total}. The ${plural(run.written, 'frame')} already written stay in:`,
    destination: `${run.title.destination}/`,
    dropped: waiting ? `${waiting} waiting export${waiting > 1 ? 's are' : ' is'} dropped too.` : '',
  };
}

/** A destination for a line: "→ /Users/eva/…/scan-2/export/". */
export const destinationLine = (path: string, max = 62) => `→ ${middleCut(`${path}/`, max)}`;
