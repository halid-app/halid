import { setupChangeText } from '../../domain/setups';
import { useApp } from '../../store/app';
import { cancel, ConfirmDialog } from '../app/ConfirmDialog';

/**
 * A scan opened whose setup was edited since it was made (FR-LENS-02): what
 * changed, and whether the scan takes it. Not now asks again next time.
 */
export function NewerSetupDialog() {
  const offer = useApp((s) => s.newerSetup);
  const changes = offer?.changes ?? [];
  const mirror = changes.some((c) => c.type === 'mirrored');
  return (
    <ConfirmDialog
      overlay="newerSetup"
      when={!!offer}
      title={`${offer?.name} has changed`}
      heading={<>“{offer?.name}” has changed since this scan was made</>}
      text={
        <>
          Use it for this scan? Every variant renders again. Corrections, accepted states and crops are kept
          {mirror ? ', and frames you flipped by hand stay as they are' : ''}.
        </>
      }
      width="w-[520px]"
      component="NewerSetupDialog"
      actions={[
        { label: 'Keep as it was', command: 'setup.keepOwn' },
        cancel('Not now'),
        { label: 'Use it', command: 'setup.takeNewer', primary: true },
      ]}
    >
      <ul className="flex flex-col gap-1.5 rounded-control border border-line-card px-3 py-2.5 text-[12.5px] leading-normal text-fg">
        {changes.map((c) => (
          <li key={c.type}>{setupChangeText(c)}</li>
        ))}
      </ul>
    </ConfirmDialog>
  );
}
