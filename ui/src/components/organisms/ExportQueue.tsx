import type { JobView } from '../../backend/contract.gen';
import { runCommand } from '../../commands';
import {
  canReveal,
  destinationLine,
  failedLine,
  isActive,
  isFinished,
  jobName,
  jobNote,
  jobSettings,
  jobTag,
  queueSummary,
  REVEAL,
  writingText,
  type TagLook,
} from '../../domain/exportJobs';
import { keyLabel } from '../../keys/describe';
import { show, type HintSpec } from '../../keys/hints';
import { overlayScopes } from '../../keys/scopes';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { Button, ButtonKey, ProgressBar } from '../atoms';
import { HintText } from '../molecules';
import { closeDialog, DialogShell } from './Dialog';

const app = () => useApp.getState();

const HINTS: HintSpec[] = [
  { keys: ['queue.next', 'queue.previous'], each: true, label: 'choose' },
  show('queue.cancel', 'cancel · written frames stay'),
  show('queue.reveal', REVEAL.toLowerCase()),
  show('queue.clear', 'clear finished'),
  show('dialog.close', 'close'),
];

const TAG: Record<TagLook, string> = {
  running: 'border-fg-tertiary text-fg',
  waiting: 'border-dashed border-fg-faint text-fg-secondary',
  cancelled: 'border-dashed border-fg-faint text-fg-secondary',
  failed: 'border-fg text-fg',
  done: 'border-highlight bg-highlight text-app',
};

/** The frames that failed, and why (a failed frame never stops the others). */
function FailedFrames({ job }: { job: JobView }) {
  return (
    <div
      data-component="FailedFrames"
      className="flex flex-col gap-1 rounded-control border border-line-strong px-[9px] py-[7px]"
    >
      {job.failed.map((f) => {
        const line = failedLine(f);
        return (
          <div key={f.number} className="grid grid-cols-[72px_minmax(0,1fr)] gap-2 font-mono text-[11.5px]">
            <span className="text-fg">{line.frame}</span>
            <span className="wrap-anywhere text-fg-soft">{line.text}</span>
          </div>
        );
      })}
    </div>
  );
}

/** One job (v7's ExportJob): what it is of, where it goes, how it's going or how it went. */
function ExportJob({ job, at, chosen }: { job: JobView; at: number; chosen: boolean }) {
  const tag = jobTag(job);
  const note = jobNote(job);
  const dest = `${job.title.destination}/`;
  return (
    <div
      data-component="ExportJob"
      data-job={job.job}
      aria-current={chosen || undefined}
      onClick={() => useApp.setState({ queueSel: at })}
      className={cn(
        'grid cursor-pointer grid-cols-[12px_minmax(0,1fr)] gap-x-2.5 gap-y-[5px] border-b border-line-subtle py-3 pr-4 pl-2.5',
        chosen && 'bg-job-selected',
      )}
    >
      <span
        className={cn(
          'row-span-8 font-mono text-[11px] leading-[18px] font-semibold',
          chosen ? 'text-accent' : 'text-transparent',
        )}
      >
        ▸
      </span>
      <div className="flex min-w-0 items-center gap-2.5">
        <span className="min-w-0 truncate text-body font-semibold">{jobName(job)}</span>
        <div className="flex-1" />
        <span
          data-component="StateBadge"
          className={cn(
            'inline-flex h-4 flex-none items-center rounded-badge border px-[5px] font-mono text-[9.5px] leading-none font-semibold tracking-[.08em]',
            TAG[tag.look],
          )}
        >
          {tag.text}
        </span>
      </div>
      <span title={dest} className="min-w-0 truncate font-mono text-[11.5px] text-fg-tertiary">
        {destinationLine(job.title.destination)}
      </span>
      <span className="truncate font-mono text-[11px] text-fg-faint">{jobSettings(job)}</span>
      {job.state.type === 'running' && (
        <>
          <div className="flex items-center gap-2.5 pt-0.5">
            <ProgressBar
              value={job.total ? job.finished / job.total : 0}
              className="h-0.5 flex-1 bg-progress-track"
              fill="bg-progress-fill"
            />
            <span className="font-mono text-[12px] font-medium text-fg tabular-nums">
              {job.finished}/{job.total}
            </span>
          </div>
          <span className="truncate font-mono text-[11.5px] text-fg-secondary">{writingText(job)}</span>
        </>
      )}
      {job.state.type === 'waiting' && (
        <span className="text-small text-fg-tertiary">
          Waits its turn · {job.total} frame{job.total === 1 ? '' : 's'}
        </span>
      )}
      {note && <span className="font-mono text-[12px] text-pretty text-fg-soft">{note}</span>}
      {job.failed.length > 0 && <FailedFrames job={job} />}
      <div className="flex gap-1.5 pt-0.5">
        {isActive(job) && (
          <Button
            size="sm"
            className="h-6 px-2.5"
            title="Stops this export. Frames already written stay."
            onClick={(e) => {
              e.stopPropagation();
              void app().cancelJob(job.job);
            }}
          >
            Cancel
            {chosen && <ButtonKey>{keyLabel('queue.cancel')}</ButtonKey>}
          </Button>
        )}
        {canReveal(job) && (
          <Button
            size="sm"
            className="h-6 px-2.5"
            onClick={(e) => {
              e.stopPropagation();
              void app().revealJob(job.job);
            }}
          >
            {REVEAL}
            {chosen && <ButtonKey>{keyLabel('queue.reveal')}</ButtonKey>}
          </Button>
        )}
      </div>
    </div>
  );
}

/**
 * The export queue (Ctrl J; §10.6, v7's ExportQueue): running, then
 * waiting in turn, then finished, newest first, as the core orders them.
 * j k / ↑ ↓ choose, ⌫ cancels, ↵ shows the folder, C clears the finished.
 */
export function ExportQueue() {
  const sel = useApp((s) => s.queueSel);
  const jobs = useData((d) => d.exports);
  const chosen = Math.min(sel, Math.max(0, jobs.length - 1));
  const anyFinished = jobs.some(isFinished);
  return (
    <DialogShell
      overlay="queue"
      title="Exports"
      component="ExportQueue"
      screenLabel="Export queue"
      backdrop="bg-black/40"
      placement="corner"
      className="flex w-queue-panel max-w-full flex-col overflow-hidden rounded-dialog border border-line-popover bg-panel shadow-[0_18px_44px_rgba(0,0,0,.65)]"
    >
      <div id={IDS.dialogPrimary.queue} tabIndex={-1} className="flex min-h-0 flex-1 flex-col outline-none">
        <div className="flex h-12 flex-none items-center gap-3 border-b border-line-sheet px-4">
          <span className="flex-none text-[15px] font-semibold">Exports</span>
          <span className="min-w-0 truncate font-mono text-[11.5px] whitespace-nowrap text-fg-tertiary tabular-nums">
            {queueSummary(jobs)}
          </span>
          <div className="flex-1" />
          <Button
            size="sm"
            className="h-6 px-2.5 disabled:border-line-card disabled:text-fg-disabled"
            disabled={!anyFinished}
            onClick={() => runCommand('queue.clear')}
          >
            Clear finished
            <ButtonKey>{keyLabel('queue.clear')}</ButtonKey>
          </Button>
          <button
            type="button"
            onClick={closeDialog}
            className="h-6 flex-none px-1 text-small text-fg-tertiary hover:text-fg"
          >
            Close {keyLabel('dialog.close')}
          </button>
        </div>
        <div className="min-h-0 flex-1 overflow-auto">
          {jobs.length === 0 ? (
            <div className="px-4 py-7 text-[12.5px] leading-normal text-fg-tertiary">
              No exports. {keyLabel('export.open')} starts one — it runs here while you keep working.
            </div>
          ) : (
            jobs.map((j, i) => <ExportJob key={j.job} job={j} at={i} chosen={i === chosen} />)
          )}
        </div>
        <HintText
          spaced
          hints={HINTS}
          scopes={overlayScopes('queue')}
          className="h-[34px] flex-none items-center overflow-hidden border-t border-line-sheet px-4 whitespace-nowrap text-fg-faint"
        />
      </div>
    </DialogShell>
  );
}
