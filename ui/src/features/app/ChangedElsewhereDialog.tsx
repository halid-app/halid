import { scanOf } from '../../domain/elsewhere';
import { useData } from '../../store/data';
import { ConfirmDialog } from './ConfirmDialog';

/** A scan saved on another computer while it had changes to save here (FR-DATA-09): which to keep. */
export function ChangedElsewhereDialog() {
  const scan = useData((d) => d.changedElsewhere[0]);
  const name = useData((d) => (scan ? scanOf(d.rolls, scan) : ''));
  return (
    <ConfirmDialog
      overlay="changedElsewhere"
      when={!!scan}
      title="Changed on another computer"
      heading="Saved on another computer"
      text={`${name || 'This scan'} was saved on another computer while you had changes here that weren’t saved yet. Nothing was written over. Take theirs to see what was saved there: your latest changes go. Keep mine writes your version over theirs.`}
      width="w-125"
      component="ChangedElsewhereDialog"
      screenLabel="Changed on another computer"
      actions={[
        { label: 'Keep mine, over theirs', command: 'elsewhere.keepMine', variant: 'confirm' },
        { label: 'Take theirs', command: 'elsewhere.takeTheirs', variant: 'primary', primary: true },
      ]}
    />
  );
}
