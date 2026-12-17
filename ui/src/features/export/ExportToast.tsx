import { runCommand } from '../../commands';
import { finishedToast, retryLabel, REVEAL } from '../../domain/exportJobs';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { Button, ButtonKey, Toast } from '../../ui';

const app = () => useApp.getState();

export function ExportToast() {
  const job = useApp((s) => s.exportToast);
  if (!job) return null;
  const { title, extra } = finishedToast(job);
  const dismiss = () => useApp.setState({ exportToast: null });
  return (
    <Toast component="ExportToast" title={title} lines={extra}>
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
    </Toast>
  );
}
