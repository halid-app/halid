import { runCommand } from '../../commands';
import { finishedToast, retryLabel, REVEAL } from '../../domain/exportJobs';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { Button, ButtonKey } from '../../ui';

const app = () => useApp.getState();

export function ExportToast() {
  const job = useApp((s) => s.exportToast);
  if (!job) return null;
  const { title, extra } = finishedToast(job);
  const dismiss = () => useApp.setState({ exportToast: null });
  return (
    <div
      data-component="ExportToast"
      role="status"
      className="fixed right-4 bottom-queue-offset z-60 flex w-export-toast max-w-[calc(100%-(--spacing(8)))] flex-col gap-1.25 rounded-control border border-line-popover bg-toast px-3.5 pt-3 pb-2.5 shadow-toast"
    >
      <span className="font-mono text-control wrap-anywhere text-fg tabular-nums">{title}</span>
      {extra.map((x) => (
        <span key={x} className="font-mono text-meta text-fg-secondary">
          {x}
        </span>
      ))}
      <div className="flex flex-wrap justify-end gap-1.5 pt-1">
        <Button variant="text" size="24" className="px-2" onClick={dismiss}>
          Dismiss
        </Button>
        {job.failed.length > 0 && (
          <Button
            size="24"
            onClick={() => {
              dismiss();
              runCommand('queue.toggle');
            }}
          >
            Show what failed
            <ButtonKey>{keyLabel('queue.toggle')}</ButtonKey>
          </Button>
        )}
        {job.retry > 0 && (
          <Button
            size="24"
            onClick={() => {
              dismiss();
              void app().retryJob(job.job);
            }}
          >
            {retryLabel(job)}
          </Button>
        )}
        <Button
          size="24"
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
