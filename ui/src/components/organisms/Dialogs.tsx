import { runCommand } from '../../commands';
import { exportSummary } from '../../domain/exportSummary';
import { variantOf } from '../../domain/rolls';
import { keyLabel } from '../../keys/describe';
import { exportTarget, useApp } from '../../store/app';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { useCurRoll, useScans } from '../../store/hooks';
import { Badge, Button } from '../atoms';
import { DialogActions, DialogShell } from './Dialog';

const panel = 'w-[540px] max-w-full rounded-dialog border border-line bg-panel';
const confirmPanel = 'flex flex-col gap-3 rounded-dialog border border-line bg-panel px-6 py-[22px]';

/** Export (Ctrl E): lists frames that aren't accepted before exporting (FR-LAB-12). */
export function ExportDialog() {
  const open = useApp((s) => s.overlay === 'export');
  const roll = useCurRoll();
  const scans = useScans(roll);
  const screen = useApp((s) => s.screen);
  const view = useApp((s) => s.view);
  const ctl = useApp((s) => s.ctl);
  // Re-read the target whenever the open scan's frames change.
  useData((d) => d.frames);
  const close = () => runCommand('dialog.close');
  const onScan = screen === 'scan' || screen === 'detail';
  const { scan, variant } = variantOf(scans, onScan ? view : roll?.pick);
  const target = open ? exportTarget(useApp.getState()) : null;
  const sum = exportSummary(target?.states ?? []);
  const warn = sum.notAccepted > 0;
  return (
    <DialogShell
      open={open && !!roll}
      onClose={close}
      title={`Export ${roll?.name}`}
      focusId={IDS.dialogPrimary.export}
      screenLabel="Export dialog"
      className={panel}
    >
      <div className="flex flex-col gap-1.5 px-6 pt-[22px]">
        <span className="text-[16px] font-semibold">Export {roll?.name}</span>
        <span className="font-mono text-small text-fg-tertiary">
          {scan?.name} · {variant?.name} · {ctl.fmt ?? 'TIFF 16-bit'} · {ctl.spc ?? 'Adobe RGB'}
        </span>
      </div>
      <div className="flex flex-col gap-3 px-6 py-[18px]">
        {warn ? (
          <div className="flex flex-col gap-2.5 rounded-control border border-line-strong p-3.5">
            <div className="flex items-baseline gap-2.5">
              <Badge tone="bright" size="inline">
                NOT ACCEPTED
              </Badge>
              <span className="text-body">
                {sum.notAccepted} of {sum.exportable} frames haven't been accepted.
              </span>
            </div>
            {[
              ['CORRECTED', sum.corrected],
              ['AUTO', sum.auto],
            ].map(([k, v]) => (
              <div key={k} className="grid grid-cols-[96px_minmax(0,1fr)] gap-2.5 font-mono text-small">
                <span className="text-fg-tertiary">{k}</span>
                <span className="text-pretty text-fg">{v}</span>
              </div>
            ))}
          </div>
        ) : (
          <div className="text-body text-fg-soft">All {sum.accepted} frames are accepted.</div>
        )}
        <div className="font-mono text-small text-fg-muted">
          {sum.skipped ? `Skipped, never exported: ${sum.skipped}` : 'No skipped frames'}
        </div>
        <div className="font-mono text-small text-fg-muted">→ {target?.path}/export</div>
      </div>
      <DialogActions className="border-t border-well-line px-6 pt-3.5 pb-5">
        <Button variant="ghost" size="lg" className="px-3" onClick={close}>
          Cancel
        </Button>
        {warn && (
          <Button size="lg" className="px-3" onClick={() => runCommand('export.all')}>
            Export all {sum.exportable}
          </Button>
        )}
        <Button
          id={IDS.dialogPrimary.export}
          variant="primary"
          size="lg"
          className="focus:outline focus:outline-offset-2 focus:outline-accent"
          onClick={() => runCommand('export.accepted')}
        >
          {warn ? `Export ${sum.accepted} accepted` : `Export ${sum.accepted}`}
        </Button>
      </DialogActions>
    </DialogShell>
  );
}

/** Delete variant (⌫ on the roll page). A scan's last variant can't be deleted. */
export function DeleteVariantDialog() {
  const open = useApp((s) => s.overlay === 'delVar');
  const roll = useCurRoll();
  const scans = useScans(roll);
  const sel = useApp((s) => s.rowSel);
  const { scan, variant } = variantOf(scans, sel);
  const close = () => runCommand('dialog.close');
  const isPick = !!scan && !!variant && roll?.pick?.scan === scan.id && roll.pick.variant === variant.id;
  const at = variant ? (scan?.variants.indexOf(variant) ?? 0) : 0;
  const next = scan?.variants[at === 0 ? 1 : at - 1];
  return (
    <DialogShell
      open={open && !!variant}
      onClose={close}
      title={`Delete variant ${variant?.name}`}
      focusId={IDS.dialogPrimary.delVar}
      className={`w-[460px] ${confirmPanel}`}
    >
      <span className="text-[16px] font-semibold">Delete variant “{variant?.name}”?</span>
      <span className="leading-[1.55] text-pretty text-fg-secondary">
        Its corrections and accept/skip states for {scan?.name} are removed. The RAW files, other variants and past
        exports stay.
      </span>
      {isPick && next && (
        <span className="text-[12.5px] text-fg">It's the roll's pick — “{next.name}” becomes the pick.</span>
      )}
      <DialogActions className="pt-1.5">
        <Button variant="ghost" size="lg" className="px-3 text-[13.33px]" onClick={close}>
          Cancel {keyLabel('dialog.close')}
        </Button>
        <Button
          id={IDS.dialogPrimary.delVar}
          variant="confirm"
          size="lg"
          className="text-[13.33px] focus:outline focus:outline-offset-2 focus:outline-accent"
          onClick={() => runCommand('variant.deleteConfirm')}
        >
          Delete variant {keyLabel('variant.deleteConfirm')}
        </Button>
      </DialogActions>
    </DialogShell>
  );
}

/** Remove from library: nothing on disk is deleted. */
export function RemoveDialog() {
  const open = useApp((s) => s.overlay === 'remove');
  const roll = useCurRoll();
  const scans = useScans(roll);
  const close = () => runCommand('dialog.close');
  const path = variantOf(scans, roll?.pick).scan?.entry.path;
  return (
    <DialogShell
      open={open && !!roll}
      onClose={close}
      title={`Remove ${roll?.name}`}
      focusId={IDS.dialogPrimary.remove}
      className={`w-[480px] ${confirmPanel}`}
    >
      <span className="text-[16px] font-semibold">Remove {roll?.name} from the library?</span>
      <span className="leading-[1.55] text-pretty text-fg-secondary">
        Nothing is deleted. The RAW files, the roll's settings and any exports stay on disk. Import the folder again to
        bring it back.
      </span>
      <span className="font-mono text-small text-fg-muted">{path}</span>
      <DialogActions className="pt-1.5">
        <Button variant="ghost" size="lg" className="px-3 text-[13.33px]" onClick={close}>
          Cancel
        </Button>
        <Button
          id={IDS.dialogPrimary.remove}
          variant="confirm"
          size="lg"
          className="text-[13.33px] focus:outline focus:outline-offset-2 focus:outline-accent"
          onClick={() => runCommand('remove.confirm')}
        >
          Remove from library
        </Button>
      </DialogActions>
    </DialogShell>
  );
}
