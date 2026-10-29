import { runCommand } from '../../commands';
import { finishedToast, REVEAL } from '../../domain/exportJobs';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { Button, ButtonKey } from '../../ui';

const app = () => useApp.getState();

/**
 * A finished export (v7's ExportToast; bottom right, 9 s): how many frames,
 * where, what happened to files that were there, the first failures, and
 * the folder.
 */
export function ExportToast() {
  const job = useApp((s) => s.exportToast);
  if (!job) return null;
  const { title, extra } = finishedToast(job);
  const dismiss = () => useApp.setState({ exportToast: null });
  return (
    <div
      data-component="ExportToast"
      role="status"
      className="fixed right-4 bottom-queue-offset z-60 flex w-export-toast max-w-[calc(100%-32px)] flex-col gap-[5px] rounded-control border border-line-popover bg-toast px-3.5 pt-3 pb-2.5 shadow-[0_8px_24px_rgba(0,0,0,.5)]"
    >
      <span className="font-mono text-[12.5px] wrap-anywhere text-fg tabular-nums">{title}</span>
      {extra.map((x) => (
        <span key={x} className="font-mono text-[11.5px] text-fg-secondary">
          {x}
        </span>
      ))}
      <div className="flex justify-end gap-1.5 pt-1">
        <Button variant="ghost" size="sm" className="h-6 px-2 text-fg-tertiary" onClick={dismiss}>
          Dismiss
        </Button>
        {job.failed.length > 0 && (
          <Button
            size="sm"
            className="h-6 px-2.5"
            onClick={() => {
              dismiss();
              runCommand('queue.toggle');
            }}
          >
            Show what failed
            <ButtonKey>{keyLabel('queue.toggle')}</ButtonKey>
          </Button>
        )}
        <Button
          size="sm"
          className="h-6 px-2.5"
          onClick={() => {
            dismiss();
            void app().revealJob(job.job);
          }}
        >
          {REVEAL}
        </Button>
      </div>
    </div>
  );
}
