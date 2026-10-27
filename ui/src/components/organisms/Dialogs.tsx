import type { ScanId } from '../../backend/contract.gen';
import { runCommand } from '../../commands';
import { parseChangelog, since } from '../../domain/changelog';
import { isActive, quitText } from '../../domain/exportJobs';
import { middleCut } from '../../domain/template';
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
import { useAppInfo } from '../../hooks/useAppInfo';
import { useCurRoll, useScans } from '../../store/hooks';
import { Badge, Button, KeyCap } from '../atoms';
import { ChangelogText } from '../molecules';
import { DialogActions, DialogShell } from './Dialog';

const confirmPanel = 'flex flex-col gap-3 rounded-dialog border border-line bg-panel px-6 py-[22px]';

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
          className="text-[13.33px] focus:focus-ring"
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
          className="text-[13.33px] focus:focus-ring"
          onClick={() => runCommand('removeScan.confirm')}
        >
          Remove from library {keyLabel('removeScan.confirm')}
        </Button>
      </DialogActions>
    </DialogShell>
  );
}

/** "Start over" (#224): a scan whose settings are damaged with no good copy is made anew; nothing is deleted. */
export function StartOverDialog() {
  const open = useApp((s) => s.overlay === 'startOver');
  const roll = useCurRoll();
  const scans = useScans(roll);
  const id = useApp((s) => s.startingOver);
  const scan = scans.find((sc) => sc.id === id);
  const close = () => runCommand('dialog.close');
  return (
    <DialogShell
      open={open && !!scan}
      onClose={close}
      title={`Start ${scan?.name} over`}
      focusId={IDS.dialogPrimary.startOver}
      className={`w-[480px] ${confirmPanel}`}
    >
      <span className="text-[16px] font-semibold">Start {scan?.name} over?</span>
      <span className="leading-[1.55] text-pretty text-fg-secondary">
        Its settings are damaged and have no good copy, so it can’t open. Halid moves them aside, into .halid.damaged
        beside the RAW files, and reads the RAW files again as a new scan of this roll: every frame starts from auto,
        and the roll’s details stay. Nothing is deleted.
      </span>
      <DialogActions className="pt-1.5">
        <Button variant="ghost" size="lg" className="px-3 text-[12.5px]" onClick={close}>
          Cancel {keyLabel('dialog.close')}
        </Button>
        <Button
          id={IDS.dialogPrimary.startOver}
          variant="confirm"
          size="lg"
          className="text-[13.33px] focus:focus-ring"
          onClick={() => runCommand('startOver.confirm')}
        >
          Start over {keyLabel('startOver.confirm')}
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
          {status === 'NONE'
            ? 'This setup has no flat-field — edge falloff stays in the scans.'
            : `Its flat-field is ${status}.`}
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
          className="text-[12.5px] focus:focus-ring"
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
          className="text-[13.33px] focus:focus-ring"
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
            className="text-[12.5px] focus:focus-ring"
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
            className="text-[12.5px] focus:focus-ring"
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
        {!copied && (
          <span className="text-[12.5px]">Nothing copied yet — press {clipboardLabel('copy')} on a frame first.</span>
        )}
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
            className="text-[12.5px] focus:focus-ring"
            onClick={() => runCommand('paste.confirm')}
          >
            Paste {keyLabel('paste.confirm')}
          </Button>
        </DialogActions>
      </div>
    </DialogShell>
  );
}

/** Quitting while an export runs (§10.6, v7's QuitWhileExporting): what stops, and what stays. */
export function QuitDialog() {
  const open = useApp((s) => s.overlay === 'quit');
  const jobs = useData((d) => d.exports);
  const close = () => runCommand('dialog.close');
  const q = quitText(jobs);
  return (
    <DialogShell
      open={open}
      onClose={close}
      title="Quit while exporting"
      focusId={IDS.dialogPrimary.quit}
      screenLabel="Quit while exporting"
      className={`w-[500px] max-w-full ${confirmPanel}`}
    >
      <div data-component="QuitWhileExporting" className="flex flex-col gap-3">
        <span className="text-[16px] font-semibold">Quit while exporting?</span>
        <span className="leading-[1.55] text-pretty text-fg-secondary">{q.text}</span>
        {q.destination && (
          <span title={q.destination} className="truncate font-mono text-small text-fg-soft">
            {middleCut(q.destination, 64)}
          </span>
        )}
        {q.dropped && <span className="text-[12.5px] text-fg">{q.dropped}</span>}
        <DialogActions className="pt-1.5">
          <Button variant="ghost" size="lg" className="px-3" onClick={close}>
            Keep exporting {keyLabel('dialog.close')}
          </Button>
          <Button
            id={IDS.dialogPrimary.quit}
            variant="confirm"
            size="lg"
            className="focus:focus-ring"
            onClick={() => runCommand('quit.confirm')}
          >
            Quit and cancel the export {keyLabel('quit.confirm')}
          </Button>
        </DialogActions>
      </div>
    </DialogShell>
  );
}

/**
 * A newer release's notes: the releases after the running one, when they're a
 * changelog's (the manifest carries the latest few, NFR-DIST-02); else as written.
 */
function UpdateNotes({ notes, version, running }: { notes: string; version: string; running: string | undefined }) {
  const versions = parseChangelog(notes);
  const newer = running ? since(versions, running, version) : [];
  const own = versions.filter((v) => v.version === version);
  const shown = newer.length ? newer : own.length ? own : versions;
  return shown.length ? (
    // One release is the title's: no heading of its own.
    <ChangelogText versions={shown} headings={shown.length > 1 || shown[0].version !== version} />
  ) : (
    <p className="leading-[1.55] whitespace-pre-wrap text-fg-secondary">{notes}</p>
  );
}

/** A newer release (NFR-DIST-02): its version and notes, installed only when asked, never during an export. */
export function UpdateDialog() {
  const open = useApp((s) => s.overlay === 'update');
  const update = useApp((s) => s.update);
  const exporting = useData((d) => d.exports.some(isActive));
  const running = useAppInfo(open)?.version;
  const close = () => runCommand('dialog.close');
  return (
    <DialogShell
      open={open && !!update}
      onClose={close}
      title={update ? `Halid ${update.version} is out` : 'An update'}
      focusId={IDS.dialogPrimary.update}
      screenLabel="An update"
      className={`w-[520px] max-w-full ${confirmPanel}`}
    >
      <div data-component="UpdateDialog" className="flex flex-col gap-3">
        <span className="text-[16px] font-semibold">Halid {update?.version} is out</span>
        {update?.notes && (
          <div data-part="notes" className="max-h-[320px] overflow-auto">
            <UpdateNotes notes={update.notes} version={update.version} running={running} />
          </div>
        )}
        <span className="text-[12.5px] leading-[1.55] text-fg-tertiary">
          {exporting
            ? 'It can be installed once the export is written.'
            : 'Halid saves everything, installs it and starts again. Your rolls and settings stay as they are.'}
        </span>
        <DialogActions className="pt-1.5">
          <Button variant="ghost" size="lg" className="px-3" onClick={close}>
            Later {keyLabel('dialog.close')}
          </Button>
          <Button
            id={IDS.dialogPrimary.update}
            variant="primary"
            size="lg"
            className="focus:focus-ring"
            disabled={exporting}
            onClick={() => runCommand('update.install')}
          >
            Install and restart {keyLabel('update.install')}
          </Button>
        </DialogActions>
      </div>
    </DialogShell>
  );
}
