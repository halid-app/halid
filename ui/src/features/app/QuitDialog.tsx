import { quitText } from '../../domain/exportJobs';
import { middleCut } from '../../domain/template';
import { useData } from '../../store/data';
import { cancel, ConfirmDialog, ConfirmNote } from './ConfirmDialog';

/** Quitting while an export runs (§10.6, v7's QuitWhileExporting): what stops, and what stays. */
export function QuitDialog() {
  const jobs = useData((d) => d.exports);
  const q = quitText(jobs);
  return (
    <ConfirmDialog
      overlay="quit"
      title="Quit while exporting"
      heading="Quit while exporting?"
      text={q.text}
      width="w-[500px]"
      component="QuitWhileExporting"
      screenLabel="Quit while exporting"
      actions={[
        cancel('Keep exporting'),
        { label: 'Quit and cancel the export', command: 'quit.confirm', variant: 'confirm', primary: true },
      ]}
    >
      {q.destination && (
        <span title={q.destination} className="truncate font-mono text-small text-fg-soft">
          {middleCut(q.destination, 64)}
        </span>
      )}
      {q.dropped && <ConfirmNote>{q.dropped}</ConfirmNote>}
    </ConfirmDialog>
  );
}
