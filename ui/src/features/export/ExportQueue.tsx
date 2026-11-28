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
  retryLabel,
  writingText,
  type TagLook,
} from '../../domain/exportJobs';
import { keyLabel } from '../../keys/describe';
import { resolveHints, show, type HintSpec } from '../../keys/hints';
import { overlayScopes } from '../../keys/scopes';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { Badge, Button, ButtonKey, ProgressBar, SelectionMarker, HintText } from '../../ui';
import { closeDialog, DialogShell } from '../app/Dialog';

const app = () => useApp.getState();

/** The chosen job's own key: cancel while it runs or waits, then export what it didn't write. */
const hints = (job: JobView | undefined): HintSpec[] => [
  { keys: ['queue.next', 'queue.previous'], each: true, label: 'choose' },
  ...(job && isActive(job) ? [show('queue.cancel', 'cancel · written frames stay')] : []),
  ...(job?.retry ? [show('queue.retry', 'export what it didn’t write')] : []),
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
      className="flex flex-col gap-1 rounded-control border border-line-strong px-2.25 py-1.75"
    >
      {job.failed.map((f) => {
        const line = failedLine(f);
        return (
          <div key={f.number} className="grid grid-cols-[72px_minmax(0,1fr)] gap-2 font-mono text-meta">
            <span className="text-fg">{line.frame}</span>
            <span className="wrap-anywhere text-fg-soft">{line.text}</span>
          </div>
        );
      })}
    </div>
  );
}

function ExportJob({ job, at, chosen, armed }: { job: JobView; at: number; chosen: boolean; armed: boolean }) {
  const tag = jobTag(job);
  const note = jobNote(job);
  const dest = `${job.title.destination}/`;
  return (
    <div
      data-component="ExportJob"
      data-job={job.job}
      aria-current={chosen || undefined}
      onClick={() => useApp.setState({ queueSel: at, cancelArmed: null })}
      className={cn(
        'grid cursor-pointer grid-cols-[12px_minmax(0,1fr)] gap-x-2.5 gap-y-1.25 border-b border-line-subtle py-3 pr-4 pl-2.5',
        chosen && 'bg-job-selected',
      )}
    >
      <SelectionMarker on={chosen} className="row-span-8 leading-4.5" />
      <div className="flex min-w-0 items-center gap-2.5">
        <span className="min-w-0 truncate text-body font-semibold">{jobName(job)}</span>
        <div className="flex-1" />
        <Badge data-component="StateBadge" className={TAG[tag.look]}>
          {tag.text}
        </Badge>
      </div>
      <span title={dest} className="min-w-0 truncate font-mono text-meta text-fg-tertiary">
        {destinationLine(job.title.destination)}
      </span>
      <span className="truncate font-mono text-caption text-fg-faint">{jobSettings(job)}</span>
      {job.state.type === 'running' && (
        <>
          <div className="flex items-center gap-2.5 pt-0.5">
            <ProgressBar
              value={job.total ? job.finished / job.total : 0}
              className="h-0.5 flex-1 bg-progress-track"
              fill="bg-progress-fill"
            />
            <span className="font-mono text-small font-medium text-fg tabular-nums">
              {job.finished}/{job.total}
            </span>
          </div>
          <span className="truncate font-mono text-meta text-fg-secondary">{writingText(job)}</span>
        </>
      )}
      {job.state.type === 'waiting' && (
        <span className="text-small text-fg-tertiary">
          Waits its turn · {job.total} frame{job.total === 1 ? '' : 's'}
        </span>
      )}
      {note && <span className="font-mono text-small text-pretty text-fg-soft">{note}</span>}
      {job.failed.length > 0 && <FailedFrames job={job} />}
      <div className="flex gap-1.5 pt-0.5">
        {isActive(job) && (
          <Button
            size="24"
            title="Stops this export. Frames already written stay."
            className={cn(armed && 'border-fg text-fg')}
            onClick={(e) => {
              e.stopPropagation();
              void app().cancelJob(job.job);
            }}
          >
            {armed ? 'Stop it? Press again' : 'Cancel'}
            {chosen && <ButtonKey>{keyLabel('queue.cancel')}</ButtonKey>}
          </Button>
        )}
        {job.retry > 0 && (
          <Button
            size="24"
            title="The same names and settings, for the frames this export didn’t write."
            onClick={(e) => {
              e.stopPropagation();
              void app().retryJob(job.job);
            }}
          >
            {retryLabel(job)}
            {chosen && <ButtonKey>{keyLabel('queue.retry')}</ButtonKey>}
          </Button>
        )}
        {canReveal(job) && (
          <Button
            size="24"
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

/** The export queue (§10.6), in the core's order: running, then waiting in turn, then finished, newest first. */
export function ExportQueue() {
  const sel = useApp((s) => s.queueSel);
  const armed = useApp((s) => s.cancelArmed);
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
      className="flex w-queue-panel max-w-full flex-col overflow-hidden rounded-dialog border border-line-popover bg-panel shadow-panel"
    >
      <div id={IDS.dialogPrimary.queue} tabIndex={-1} className="flex min-h-0 flex-1 flex-col outline-none">
        <div className="flex h-12 flex-none items-center gap-3 border-b border-line-sheet px-4">
          <span className="flex-none text-heading font-semibold">Exports</span>
          <span className="min-w-0 truncate font-mono text-meta whitespace-nowrap text-fg-tertiary tabular-nums">
            {queueSummary(jobs)}
          </span>
          <div className="flex-1" />
          <Button
            size="24"
            className="disabled:border-line-card disabled:text-fg-disabled"
            disabled={!anyFinished}
            onClick={() => runCommand('queue.clear')}
          >
            Clear finished
            <ButtonKey>{keyLabel('queue.clear')}</ButtonKey>
          </Button>
          <Button variant="text" size="24" onClick={closeDialog} className="px-1">
            Close {keyLabel('dialog.close')}
          </Button>
        </div>
        <div className="min-h-0 flex-1 overflow-auto">
          {jobs.length === 0 ? (
            <div className="px-4 py-7 text-control leading-normal text-fg-tertiary">
              No exports. {keyLabel('export.open')} starts one — it runs here while you keep working.
            </div>
          ) : (
            jobs.map((j, i) => <ExportJob key={j.job} job={j} at={i} chosen={i === chosen} armed={armed === j.job} />)
          )}
        </div>
        <HintText
          spaced
          hints={resolveHints(hints(jobs[chosen]), overlayScopes('queue'))}
          className="h-8.5 flex-none items-center overflow-hidden border-t border-line-sheet px-4 whitespace-nowrap text-fg-faint"
        />
      </div>
    </DialogShell>
  );
}
