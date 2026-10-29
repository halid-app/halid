import { runCommand } from '../../commands';
import { indicator } from '../../domain/exportJobs';
import { keyLabel } from '../../keys/describe';
import { useData } from '../../store/data';
import { KeyCap, ProgressBar } from '../../ui';

/**
 * The exports, at the right end of the key-hint line (v7's
 * ExportIndicator; never over a photo): EXPORTING 12/36, its bar and
 * what waits; or EXPORTS 2 finished · 1 failed. It opens the queue.
 */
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
      className="fixed right-0 bottom-0 z-45 flex h-hint-line items-center gap-2.5 border-t border-l border-line-subtle bg-app px-3.5 text-fg hover:bg-raised"
    >
      <span className="font-mono text-[10px] font-semibold tracking-[.12em] text-fg-soft">{i.label}</span>
      {i.count && <span className="font-mono text-[11.5px] font-medium text-fg tabular-nums">{i.count}</span>}
      {i.progress !== null && (
        <ProgressBar value={i.progress} className="h-0.5 w-indicator-bar bg-selected" fill="bg-progress-fill" />
      )}
      {i.more && <span className="font-mono text-[10.5px] font-medium text-fg-tertiary">{i.more}</span>}
      <KeyCap>{keyLabel('queue.toggle')}</KeyCap>
    </button>
  );
}
