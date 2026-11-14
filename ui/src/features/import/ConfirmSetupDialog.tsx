import { findScan } from '../../domain/rolls';
import { flatStatus } from '../../domain/setups';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { cancel, ConfirmDialog, ConfirmNote } from '../app/ConfirmDialog';

/** "Change setup…", confirmed: every variant of the scan renders again (FR-LENS-02), with another setup or its own as edited since. */
export function ConfirmSetupDialog() {
  const pending = useApp((s) => s.pendingSetup);
  const setup = useData((d) => d.setups.find((s) => s.id === pending?.setup));
  const flats = useData((d) => d.flats);
  const roll = useData((d) => findScan(d.rolls, pending?.scan)?.roll);
  const entry = useData((d) => findScan(d.rolls, pending?.scan)?.entry);
  const variants = entry?.summary?.variants ?? [];
  const status = flatStatus(setup?.flatField, flats);
  const back = () => pending && useApp.getState().openSetups({ scan: pending.scan, name: pending.name });
  return (
    <ConfirmDialog
      overlay="confirmSetup"
      when={!!pending && !!setup}
      title={
        pending?.again
          ? `Update ${pending.name} to ${setup?.name} as it is`
          : `Change ${pending?.name} to ${setup?.name}`
      }
      heading={
        pending?.again ? (
          <>
            Render {pending.name} again with “{setup?.name}” as it is now?
          </>
        ) : (
          <>
            Change {pending?.name} to “{setup?.name}”?
          </>
        )
      }
      text={
        <>
          Every variant of {pending?.name} is rendered again with this setup's flat-field, distortion and mirror:{' '}
          {variants.map((v) => v.name).join(', ')}. Corrections, accepted states and crops are kept.
        </>
      }
      width="w-[500px]"
      actions={[
        { label: 'Back to setups', run: back },
        cancel(),
        { label: 'Render again', command: 'setup.apply', primary: true },
      ]}
    >
      <span className="font-mono text-small text-fg-muted">
        {roll?.name} · {entry?.summary?.frames.length ?? 0} frames × {variants.length} variant
        {variants.length === 1 ? '' : 's'}
      </span>
      {status !== 'OK' && (
        <ConfirmNote>
          {status === 'NONE'
            ? 'This setup has no flat-field — edge falloff stays in the scans.'
            : `Its flat-field is ${status}.`}
        </ConfirmNote>
      )}
    </ConfirmDialog>
  );
}
