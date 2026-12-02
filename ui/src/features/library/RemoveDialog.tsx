import { variantOf } from '../../domain/rolls';
import { useApp } from '../../store/app';
import { useRoll, useScans } from '../../store/hooks';
import { CopyableText } from '../../ui';
import { cancel, ConfirmDialog } from '../app/ConfirmDialog';

/** Remove from library: nothing on disk is deleted. */
export function RemoveDialog() {
  const roll = useRoll(useApp((s) => s.removing));
  const scans = useScans(roll);
  const path = variantOf(scans, roll?.pick).scan?.entry.path;
  return (
    <ConfirmDialog
      overlay="remove"
      when={!!roll}
      title={`Remove ${roll?.name}`}
      heading={<>Remove {roll?.name} from the library?</>}
      text={
        <>
          Nothing is deleted. The RAW files, the roll's settings and any exports stay on disk. Import the folder again
          to bring it back.
        </>
      }
      actions={[
        cancel(),
        { label: 'Remove from library', command: 'remove.confirm', variant: 'confirm', primary: true },
      ]}
    >
      <CopyableText className="font-mono text-small text-fg-tertiary">{path}</CopyableText>
    </ConfirmDialog>
  );
}
