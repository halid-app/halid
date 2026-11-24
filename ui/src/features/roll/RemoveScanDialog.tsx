import { variantOf } from '../../domain/rolls';
import { useApp } from '../../store/app';
import { useCurRoll, useScans } from '../../store/hooks';
import { cancel, ConfirmDialog, ConfirmNote } from '../app/ConfirmDialog';

/** Remove a scan (⇧⌫ on the roll page): nothing on disk is deleted; a roll's only scan goes with the roll. */
export function RemoveScanDialog() {
  const roll = useCurRoll();
  const scans = useScans(roll);
  const sel = useApp((s) => s.rowSel);
  const scan = scans.find((sc) => sc.id === sel?.scan);
  const pickAfter = useApp((s) => s.pickAfter);
  const next = pickAfter && variantOf(scans, pickAfter);
  return (
    <ConfirmDialog
      overlay="removeScan"
      when={!!scan}
      title={`Remove ${scan?.name} from the library`}
      heading={<>Remove {scan?.name} from the library?</>}
      text={
        <>
          Nothing is deleted. The scan's RAW files, its variants' settings and any exports stay on disk. The roll's
          other scans are not touched. Add the folder again as a new scan to bring it back.
        </>
      }
      actions={[
        cancel(),
        { label: 'Remove from library', command: 'removeScan.confirm', variant: 'confirm', primary: true },
      ]}
    >
      {next && (
        <ConfirmNote>
          It holds the pick — {next.scan.name} · {next.variant.name} becomes the pick.
        </ConfirmNote>
      )}
    </ConfirmDialog>
  );
}
