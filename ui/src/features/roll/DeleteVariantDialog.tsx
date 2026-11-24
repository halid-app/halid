import { variantOf } from '../../domain/rolls';
import { useApp } from '../../store/app';
import { useCurRoll, useScans } from '../../store/hooks';
import { cancel, ConfirmDialog, ConfirmNote } from '../app/ConfirmDialog';

/** Delete variant (⌫ on the roll page). A scan's last variant can't be deleted. */
export function DeleteVariantDialog() {
  const roll = useCurRoll();
  const scans = useScans(roll);
  const sel = useApp((s) => s.rowSel);
  const { scan, variant } = variantOf(scans, sel);
  const pickAfter = useApp((s) => s.pickAfter);
  const next = pickAfter && variantOf(scans, pickAfter).variant;
  return (
    <ConfirmDialog
      overlay="delVar"
      when={!!variant}
      title={`Delete variant ${variant?.name}`}
      heading={<>Delete variant “{variant?.name}”?</>}
      text={
        <>
          Its corrections and accept/skip states for {scan?.name} are removed. The RAW files, other variants and past
          exports stay.
        </>
      }
      width="w-[460px]"
      actions={[
        cancel(),
        { label: 'Delete variant', command: 'variant.deleteConfirm', variant: 'confirm', primary: true },
      ]}
    >
      {next && <ConfirmNote>It's the roll's pick — “{next.name}” becomes the pick.</ConfirmNote>}
    </ConfirmDialog>
  );
}
