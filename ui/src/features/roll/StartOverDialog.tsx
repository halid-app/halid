import { ASIDE_DAMAGED } from '../../backend/contract.gen';
import { useApp } from '../../store/app';
import { useCurRoll, useScans } from '../../store/hooks';
import { cancel, ConfirmDialog } from '../app/ConfirmDialog';

/** "Start over": a scan whose settings are damaged with no good copy is made anew; nothing is deleted. */
export function StartOverDialog() {
  const roll = useCurRoll();
  const scans = useScans(roll);
  const id = useApp((s) => s.startingOver);
  const scan = scans.find((sc) => sc.id === id);
  return (
    <ConfirmDialog
      overlay="startOver"
      when={!!scan}
      title={`Start ${scan?.name} over`}
      heading={<>Start {scan?.name} over?</>}
      text={
        <>
          Its settings are damaged and have no good copy, so it can’t open. Halid moves them aside, into .halid.
          {ASIDE_DAMAGED}
          beside the RAW files, and reads the RAW files again as a new scan of this roll: every frame starts from auto,
          and the roll’s details stay. Nothing is deleted.
        </>
      }
      actions={[cancel(), { label: 'Start over', command: 'startOver.confirm', variant: 'confirm', primary: true }]}
    />
  );
}
