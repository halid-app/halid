import { runCommand } from '../../commands';
import { indicator } from '../../domain/exportJobs';
import { keyLabel } from '../../keys/describe';
import { useData } from '../../store/data';
import { KeyCap, ProgressBar } from '../../ui';

/** At the key-hint line's end, never over a photo. */
export function ExportIndicator() {
  const jobs = useData((d) => d.exports);
  const i = indicator(jobs);
  if (!i) return null;
  return (
    <button
      type="button"
      data-component="ExportIndicator"
      title={`Export queue · ${keyLabel('queue.toggle')}`}
      onClick={() => runCommand('queue.toggle')}
      className="flex h-6 flex-none items-center gap-2.5 rounded-control px-1.5 text-fg hover:bg-row-hover"
    >
      <span className="font-mono text-micro font-semibold tracking-[.12em] text-fg-soft">{i.label}</span>
      {i.count && <span className="font-mono text-meta font-medium text-fg tabular-nums">{i.count}</span>}
      {i.progress !== null && (
        <ProgressBar value={i.progress} className="h-0.5 w-indicator-bar bg-selected" fill="bg-progress-fill" />
      )}
      {i.more && <span className="font-mono text-hint font-medium text-fg-tertiary">{i.more}</span>}
      <KeyCap>{keyLabel('queue.toggle')}</KeyCap>
    </button>
  );
}
