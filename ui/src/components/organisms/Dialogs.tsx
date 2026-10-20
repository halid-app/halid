import type { ScanId } from '../../backend/contract.gen';
import { runCommand } from '../../commands';
import { blockText, NOTES, offerLabel, settingsLine } from '../../domain/exportPlan';
import { frameRanges } from '../../domain/ranges';
import { PASTE_GROUPS } from '../../domain/paste';
import { briefText, foundText, scanName } from '../../domain/relink';
import { clipboardLabel } from '../../keys/clipboardKeys';
import { cn } from '../../lib/cn';
import { variantOf } from '../../domain/rolls';
import { flatStatus } from '../../domain/setups';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { useCurRoll, useScans } from '../../store/hooks';
import { Badge, Button, KeyCap } from '../atoms';
import { DialogActions, DialogShell } from './Dialog';

const panel = 'w-[540px] max-w-full rounded-dialog border border-line bg-panel';
const confirmPanel = 'flex flex-col gap-3 rounded-dialog border border-line bg-panel px-6 py-[22px]';

/**
 * Export (Ctrl E): the core's plan (FR-LAB-12): the frames that aren't
 * accepted, the offers, where the files go, or what stops it.
 */
export function ExportDialog() {
  const open = useApp((s) => s.overlay === 'export');
  const plan = useApp((s) => s.exportPlan);
  const roll = useData((d) => (plan ? d.rolls[plan.roll] : undefined));
  const close = () => runCommand('dialog.close');
  if (!plan) return null;
  const notAccepted = plan.corrected.length + plan.auto.length;
  const exportable = plan.accepted.length + notAccepted;
  const [main, other] = plan.offers;
  const blocked = !!plan.blocked || !main;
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
          Scan {plan.scanNumber} · {plan.variantName}
          {plan.pick ? ' · the roll’s pick' : ''} · {settingsLine(plan)}
        </span>
      </div>
      <div className="flex flex-col gap-3 px-6 py-[18px]">
        {notAccepted > 0 ? (
          <div className="flex flex-col gap-2.5 rounded-control border border-line-strong p-3.5">
            <div className="flex items-baseline gap-2.5">
              <Badge tone="bright" size="inline">
                NOT ACCEPTED
              </Badge>
              <span className="text-body">
                {notAccepted} of {exportable} frames haven't been accepted.
              </span>
            </div>
            {(
              [
                ['CORRECTED', plan.corrected],
                ['AUTO', plan.auto],
              ] as const
            ).map(([k, v]) => (
              <div key={k} className="grid grid-cols-[96px_minmax(0,1fr)] gap-2.5 font-mono text-small">
                <span className="text-fg-tertiary">{k}</span>
                <span className="text-pretty text-fg">{frameRanges(v)}</span>
              </div>
            ))}
          </div>
        ) : (
          exportable > 0 && <div className="text-body text-fg-soft">All {plan.accepted.length} frames are accepted.</div>
        )}
        <div className="font-mono text-small text-fg-muted">
          {plan.skipped.length ? `Skipped, never exported: ${frameRanges(plan.skipped)}` : 'No skipped frames'}
        </div>
        {plan.destination && <div className="font-mono text-small text-fg-muted">→ {plan.destination}</div>}
        {plan.blocked && <div className="text-body text-fg">{blockText(plan.blocked)}</div>}
      </div>
      <DialogActions className="border-t border-well-line px-6 pt-3.5 pb-5">
        {plan.note && <span className="mr-auto self-center text-body text-fg">{NOTES[plan.note]}</span>}
        <Button variant="ghost" size="lg" className="px-3" onClick={close}>
          Cancel
        </Button>
        {other && (
          <Button size="lg" className="px-3" disabled={blocked} onClick={() => runCommand('export.all')}>
            {offerLabel(other, plan)}
          </Button>
        )}
        <Button
          id={IDS.dialogPrimary.export}
          variant="primary"
          size="lg"
          className="focus:outline focus:outline-offset-2 focus:outline-accent"
          disabled={blocked}
          onClick={() => runCommand('export.accepted')}
        >
          {main ? offerLabel(main, plan) : 'Export'}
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

/** Remove a scan (⇧⌫ on the roll page): nothing on disk is deleted; a roll's only scan goes with the roll. */
export function RemoveScanDialog() {
  const open = useApp((s) => s.overlay === 'removeScan');
  const roll = useCurRoll();
  const scans = useScans(roll);
  const sel = useApp((s) => s.rowSel);
  const scan = scans.find((sc) => sc.id === sel?.scan);
  const close = () => runCommand('dialog.close');
  // The pick moves as the core moves it: to the first variant of the
  // library's first other scan that has one.
  const holdsPick = !!scan && roll?.pick?.scan === scan.id;
  const next = roll?.scans.find((e) => e.id !== scan?.id && e.summary?.variants.length);
  const other = scans.find((sc) => sc.id === next?.id);
  return (
    <DialogShell
      open={open && !!scan}
      onClose={close}
      title={`Remove ${scan?.name} from the library`}
      focusId={IDS.dialogPrimary.removeScan}
      className={`w-[480px] ${confirmPanel}`}
    >
      <span className="text-[16px] font-semibold">Remove {scan?.name} from the library?</span>
      <span className="leading-[1.55] text-pretty text-fg-secondary">
        Nothing is deleted. The scan's RAW files, its variants' settings and any exports stay on disk. The roll's other
        scans are not touched. Add the folder again as a new scan to bring it back.
      </span>
      {holdsPick && other?.variants[0] && (
        <span className="text-[12.5px] text-fg">
          It holds the pick — {other.name} · {other.variants[0].name} becomes the pick.
        </span>
      )}
      <DialogActions className="pt-1.5">
        <Button variant="ghost" size="lg" className="px-3 text-[12.5px]" onClick={close}>
          Cancel {keyLabel('dialog.close')}
        </Button>
        <Button
          id={IDS.dialogPrimary.removeScan}
          variant="confirm"
          size="lg"
          className="text-[13.33px] focus:outline focus:outline-offset-2 focus:outline-accent"
          onClick={() => runCommand('removeScan.confirm')}
        >
          Remove from library {keyLabel('removeScan.confirm')}
        </Button>
      </DialogActions>
    </DialogShell>
  );
}

/** "Change setup…", confirmed: every variant of the scan renders again (FR-LENS-02). */
export function ConfirmSetupDialog() {
  const open = useApp((s) => s.overlay === 'confirmSetup');
  const pending = useApp((s) => s.pendingSetup);
  const setup = useData((d) => d.setups.find((s) => s.id === pending?.setup));
  const flats = useData((d) => d.flats);
  const roll = useData((d) => Object.values(d.rolls).find((r) => r.scans.some((e) => e.id === pending?.scan)));
  const entry = roll?.scans.find((e) => e.id === pending?.scan);
  const variants = entry?.summary?.variants ?? [];
  const status = flatStatus(setup?.flatField, flats);
  const close = () => runCommand('dialog.close');
  const back = () => pending && useApp.getState().openSetups({ scan: pending.scan, name: pending.name });
  return (
    <DialogShell
      open={open && !!pending && !!setup}
      onClose={close}
      title={`Change ${pending?.name} to ${setup?.name}`}
      focusId={IDS.dialogPrimary.confirmSetup}
      className={`w-[500px] ${confirmPanel}`}
    >
      <span className="text-[16px] font-semibold">
        Change {pending?.name} to “{setup?.name}”?
      </span>
      <span className="leading-[1.55] text-pretty text-fg-secondary">
        Every variant of {pending?.name} is rendered again with this setup's flat-field and distortion:{' '}
        {variants.map((v) => v.name).join(', ')}. Corrections, accepted states and crops are kept.
      </span>
      <span className="font-mono text-small text-fg-muted">
        {roll?.name} · {entry?.summary?.frames.length ?? 0} frames × {variants.length} variant
        {variants.length === 1 ? '' : 's'}
      </span>
      {status !== 'OK' && (
        <span className="text-[12.5px]">
          {status === 'NONE' ? 'This setup has no flat-field — edge falloff stays in the scans.' : `Its flat-field is ${status}.`}
        </span>
      )}
      <DialogActions className="pt-1.5">
        <Button variant="ghost" size="lg" className="px-3 text-[12.5px]" onClick={back}>
          Back to setups
        </Button>
        <Button variant="ghost" size="lg" className="px-3 text-[12.5px]" onClick={close}>
          Cancel {keyLabel('dialog.close')}
        </Button>
        <Button
          id={IDS.dialogPrimary.confirmSetup}
          variant="primary"
          size="lg"
          className="text-[12.5px] focus:outline focus:outline-offset-2 focus:outline-accent"
          onClick={() => runCommand('setup.apply')}
        >
          Render again {keyLabel('setup.apply')}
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

/** The scans' names, "Roll · Scan N", as the library has them now. */
function useScanNames() {
  const rolls = useData((d) => d.rolls);
  const setups = useData((d) => d.setups);
  const flats = useData((d) => d.flats);
  return (scan: ScanId) => scanName(Object.values(rolls), scan, setups, flats);
}

/** "Locate…" found the scan, and other offline scans where they moved with it (FR-LIB-11). */
export function RelinkNoticeDialog() {
  const open = useApp((s) => s.overlay === 'relinkNotice');
  const relink = useApp((s) => s.relink);
  const rolls = useData((d) => d.rolls);
  const named = useScanNames();
  const close = () => runCommand('dialog.close');
  const pathOf = (scan: ScanId) =>
    Object.values(rolls)
      .flatMap((r) => r.scans)
      .find((s) => s.id === scan)?.path;
  return (
    <DialogShell
      open={open && !!relink}
      onClose={close}
      title="Relinked"
      focusId={IDS.dialogPrimary.relinkNotice}
      className={`w-[520px] ${confirmPanel}`}
    >
      <div data-component="RelinkNotice" className="flex flex-col gap-3">
        <span className="flex items-center gap-2.5">
          <Badge tone="bright" size="md">
            RELINKED
          </Badge>
          <span className="text-[16px] font-semibold">{relink && rolls[relink.roll]?.name} is back online</span>
        </span>
        <span className="leading-[1.55] text-fg-secondary">{foundText(relink?.others.length ?? 0)}</span>
        <div className="flex flex-col gap-1.5 rounded-control border border-line-card px-3 py-2.5">
          {relink?.others.map((scan) => (
            <div key={scan} className="flex flex-col gap-0.5">
              <span className="text-[13px]">{named(scan)}</span>
              <span className="font-mono text-[11.5px] text-fg-tertiary">{pathOf(scan)}</span>
            </div>
          ))}
        </div>
        <DialogActions>
          <Button
            id={IDS.dialogPrimary.relinkNotice}
            variant="primary"
            size="lg"
            className="text-[12.5px] focus:outline focus:outline-offset-2 focus:outline-accent"
            onClick={close}
          >
            OK {keyLabel('relink.ok')}
          </Button>
        </DialogActions>
      </div>
    </DialogShell>
  );
}

/** "Locate…" chose a folder that isn't this scan's: what was expected, and what it holds. */
export function RelinkErrorDialog() {
  const open = useApp((s) => s.overlay === 'relinkError');
  const relink = useApp((s) => s.relink);
  const named = useScanNames();
  const close = () => runCommand('dialog.close');
  const refused = relink?.refused;
  return (
    <DialogShell
      open={open && !!refused}
      onClose={close}
      title="Not this scan"
      focusId={IDS.dialogPrimary.relinkError}
      className={`w-[560px] ${confirmPanel}`}
    >
      <div data-component="RelinkError" className="flex flex-col gap-3">
        <span className="flex items-center gap-2.5">
          <Badge tone="fallback" size="md">
            NOT THIS SCAN
          </Badge>
          <span className="text-[16px] font-semibold">This folder holds a different scan</span>
        </span>
        {refused && (
          <div className="grid grid-cols-[76px_minmax(0,1fr)] gap-x-3 gap-y-1.5 text-[12.5px] leading-normal">
            <span className="text-fg-tertiary">Expected</span>
            <span>{briefText(refused.expected, named)}</span>
            <span className="text-fg-tertiary">Found</span>
            <span>{briefText(refused.found, named)}</span>
            <span className="text-fg-tertiary">Folder</span>
            <span className="font-mono text-fg-secondary">{relink.path}</span>
          </div>
        )}
        <DialogActions className="pt-1">
          <Button variant="ghost" size="lg" className="px-3 text-[12.5px]" onClick={close}>
            Cancel {keyLabel('dialog.close')}
          </Button>
          <Button size="lg" className="text-[12.5px]" onClick={() => runCommand('relink.importInstead')}>
            Import as a new scan instead
          </Button>
          <Button
            id={IDS.dialogPrimary.relinkError}
            variant="primary"
            size="lg"
            className="text-[12.5px] focus:outline focus:outline-offset-2 focus:outline-accent"
            onClick={() => runCommand('relink.another')}
          >
            Choose another folder… {keyLabel('relink.another')}
          </Button>
        </DialogActions>
      </div>
    </DialogShell>
  );
}

/** Paste, choosing what (FR-ROLL-02): the groups, with what was copied in each. */
export function PasteDialog() {
  const open = useApp((s) => s.overlay === 'paste');
  const choice = useApp((s) => s.pasteChoice) ?? [];
  const active = useApp((s) => s.active);
  const copied = useData((d) => d.clipboard);
  const film = useData((d) => d.open?.variant.meta.filmType ?? 'c41');
  const from = useData((d) => d.open?.variant.levels.mode ?? 'roll');
  const close = () => runCommand('dialog.close');
  return (
    <DialogShell
      open={open}
      onClose={close}
      title="Paste settings"
      focusId={IDS.dialogPrimary.paste}
      className={`w-[600px] ${confirmPanel}`}
    >
      <div data-component="PasteDialog" className="flex flex-col gap-3">
        <span className="flex flex-col gap-1">
          <span className="text-[16px] font-semibold">Paste settings to frame {active + 1}</span>
          <span className="font-mono text-[12px] text-fg-tertiary">Copied from frame {copied?.index ?? '—'}</span>
        </span>
        {!copied && <span className="text-[12.5px]">Nothing copied yet — press {clipboardLabel('copy')} on a frame first.</span>}
        <div className="flex flex-col gap-0.5">
          {PASTE_GROUPS.map(({ group, label, value }, i) => {
            const on = choice.includes(group);
            return (
              <button
                key={group}
                type="button"
                onClick={() => runCommand('paste.toggle', { group })}
                className="grid h-[34px] grid-cols-[24px_18px_168px_minmax(0,1fr)] items-center gap-2.5 rounded-control px-2 text-left hover:bg-press"
              >
                <KeyCap>{String(i + 1)}</KeyCap>
                <span
                  className={cn(
                    'flex size-4 items-center justify-center rounded-[2px] border font-mono text-[11px] leading-none font-semibold',
                    on ? 'border-highlight' : 'border-line-emphasis',
                  )}
                >
                  {on ? '✓' : ''}
                </span>
                <span className="text-[13px]">{label}</span>
                <span className="truncate font-mono text-[11.5px] text-fg-tertiary">
                  {copied ? value(copied, film, from) : ''}
                </span>
              </button>
            );
          })}
        </div>
        <div className="flex gap-2.5 rounded-control border border-dashed border-line-strong px-3 py-2.5 text-[12px] leading-normal text-fg-secondary">
          <span className="flex-none font-mono text-[9.5px] leading-[18px] font-semibold tracking-[.08em] text-fg">
            NEVER PASTED
          </span>
          <span>Crop and frame corners — each frame sits in its own place on the film.</span>
        </div>
        <DialogActions className="pt-1">
          <span className="font-mono text-[10.5px] text-fg-muted">
            1–{PASTE_GROUPS.length} toggle · {clipboardLabel('paste')} reuses this selection
          </span>
          <div className="flex-1" />
          <Button variant="ghost" size="lg" className="px-3 text-[12.5px]" onClick={close}>
            Cancel {keyLabel('dialog.close')}
          </Button>
          <Button
            id={IDS.dialogPrimary.paste}
            variant="primary"
            size="lg"
            className="text-[12.5px] focus:outline focus:outline-offset-2 focus:outline-accent"
            onClick={() => runCommand('paste.confirm')}
          >
            Paste {keyLabel('paste.confirm')}
          </Button>
        </DialogActions>
      </div>
    </DialogShell>
  );
}
