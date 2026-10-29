import type { ScanId } from '../../backend/contract.gen';
import { runCommand } from '../../commands';
import { parseChangelog, since } from '../../domain/changelog';
import { isActive, quitText } from '../../domain/exportJobs';
import { middleCut } from '../../domain/template';
import { PASTE_GROUPS } from '../../domain/paste';
import { briefText, foundText, scanName } from '../../domain/relink';
import { clipboardLabel } from '../../keys/clipboardKeys';
import { keyLabel, keysText } from '../../keys/describe';
import { overlayScopes } from '../../keys/scopes';
import { cn } from '../../lib/cn';
import { findScan, pickAfterDelete, pickAfterRemoveScan, variantOf } from '../../domain/rolls';
import { flatStatus } from '../../domain/setups';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { useAppInfo } from '../../hooks/useAppInfo';
import { useCurRoll, useScans } from '../../store/hooks';
import { Badge, KeyCap } from '../atoms';
import { ChangelogMarkdown, ChangelogText } from '../molecules';
import { cancel, ConfirmDialog, ConfirmNote } from '../templates/ConfirmDialog';

/** Delete variant (⌫ on the roll page). A scan's last variant can't be deleted. */
export function DeleteVariantDialog() {
  const roll = useCurRoll();
  const scans = useScans(roll);
  const sel = useApp((s) => s.rowSel);
  const { scan, variant } = variantOf(scans, sel);
  const next = pickAfterDelete(roll, scan, variant);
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

/** Remove a scan (⇧⌫ on the roll page): nothing on disk is deleted; a roll's only scan goes with the roll. */
export function RemoveScanDialog() {
  const roll = useCurRoll();
  const scans = useScans(roll);
  const sel = useApp((s) => s.rowSel);
  const scan = scans.find((sc) => sc.id === sel?.scan);
  const next = pickAfterRemoveScan(roll, scans, scan);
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

/** "Start over" (#224): a scan whose settings are damaged with no good copy is made anew; nothing is deleted. */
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
          Its settings are damaged and have no good copy, so it can’t open. Halid moves them aside, into .halid.damaged
          beside the RAW files, and reads the RAW files again as a new scan of this roll: every frame starts from auto,
          and the roll’s details stay. Nothing is deleted.
        </>
      }
      actions={[cancel(), { label: 'Start over', command: 'startOver.confirm', variant: 'confirm', primary: true }]}
    />
  );
}

/** "Change setup…", confirmed: every variant of the scan renders again (FR-LENS-02). */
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
      title={`Change ${pending?.name} to ${setup?.name}`}
      heading={
        <>
          Change {pending?.name} to “{setup?.name}”?
        </>
      }
      text={
        <>
          Every variant of {pending?.name} is rendered again with this setup's flat-field and distortion:{' '}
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

/** Remove from library: nothing on disk is deleted. */
export function RemoveDialog() {
  const roll = useCurRoll();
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
      <span className="font-mono text-small text-fg-muted">{path}</span>
    </ConfirmDialog>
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
  const relink = useApp((s) => s.relink);
  const rolls = useData((d) => d.rolls);
  const named = useScanNames();
  const pathOf = (scan: ScanId) => findScan(rolls, scan)?.entry.path;
  return (
    <ConfirmDialog
      overlay="relinkNotice"
      when={!!relink}
      title="Relinked"
      heading={<>{relink && rolls[relink.roll]?.name} is back online</>}
      badge={
        <Badge tone="bright" size="md">
          RELINKED
        </Badge>
      }
      text={foundText(relink?.others.length ?? 0)}
      width="w-[520px]"
      component="RelinkNotice"
      actions={[{ label: 'OK', command: 'relink.ok', primary: true }]}
    >
      <div className="flex flex-col gap-1.5 rounded-control border border-line-card px-3 py-2.5">
        {relink?.others.map((scan) => (
          <div key={scan} className="flex flex-col gap-0.5">
            <span className="text-[13px]">{named(scan)}</span>
            <span className="font-mono text-[11.5px] text-fg-tertiary">{pathOf(scan)}</span>
          </div>
        ))}
      </div>
    </ConfirmDialog>
  );
}

/** "Locate…" chose a folder that isn't this scan's: what was expected, and what it holds. */
export function RelinkErrorDialog() {
  const relink = useApp((s) => s.relink);
  const named = useScanNames();
  const refused = relink?.refused;
  return (
    <ConfirmDialog
      overlay="relinkError"
      when={!!refused}
      title="Not this scan"
      heading="This folder holds a different scan"
      badge={
        <Badge tone="fallback" size="md">
          NOT THIS SCAN
        </Badge>
      }
      width="w-[560px]"
      component="RelinkError"
      actions={[
        cancel(),
        { label: 'Import as a new scan instead', command: 'relink.importInstead', variant: 'outline' },
        { label: 'Choose another folder…', command: 'relink.another', primary: true },
      ]}
    >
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
    </ConfirmDialog>
  );
}

/** Where the Paste dialog's keys are looked up. */
const PASTE_SCOPES = overlayScopes('paste');

/** Paste, choosing what (FR-ROLL-02): the groups, with what was copied in each. */
export function PasteDialog() {
  const choice = useApp((s) => s.pasteChoice) ?? [];
  const active = useApp((s) => s.active);
  const copied = useData((d) => d.clipboard);
  const film = useData((d) => d.open?.variant.meta.filmType ?? 'c41');
  const from = useData((d) => d.open?.variant.levels.mode ?? 'roll');
  return (
    <ConfirmDialog
      overlay="paste"
      title="Paste settings"
      heading={<>Paste settings to frame {active + 1}</>}
      sub={<span className="font-mono text-[12px] text-fg-tertiary">Copied from frame {copied?.index ?? '—'}</span>}
      width="w-[600px]"
      component="PasteDialog"
      actions={[cancel(), { label: 'Paste', command: 'paste.confirm', primary: true }]}
      footnote={
        <span className="font-mono text-[10.5px] text-fg-muted">
          {keysText(['paste.toggle'], { range: true, scopes: PASTE_SCOPES })} toggle · {clipboardLabel('paste')} reuses
          this selection
        </span>
      }
    >
      {!copied && <ConfirmNote>Nothing copied yet — press {clipboardLabel('copy')} on a frame first.</ConfirmNote>}
      <div className="flex flex-col gap-0.5">
        {PASTE_GROUPS.map(({ group, label, value }) => {
          const on = choice.includes(group);
          // Its own key, as the key map has it: its number unless rebound (FR-KEY-06).
          const key = keyLabel({ command: 'paste.toggle', args: { group } }, PASTE_SCOPES);
          return (
            <button
              key={group}
              type="button"
              onClick={() => runCommand('paste.toggle', { group })}
              className="grid h-[34px] grid-cols-[24px_18px_168px_minmax(0,1fr)] items-center gap-2.5 rounded-control px-2 text-left hover:bg-press"
            >
              {key ? <KeyCap>{key}</KeyCap> : <span />}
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
    </ConfirmDialog>
  );
}

/** Quitting while an export runs (§10.6, v7's QuitWhileExporting): what stops, and what stays. */
export function QuitDialog() {
  const jobs = useData((d) => d.exports);
  const q = quitText(jobs);
  return (
    <ConfirmDialog
      overlay="quit"
      title="Quit while exporting"
      heading="Quit while exporting?"
      text={q.text}
      width="w-[500px]"
      component="QuitWhileExporting"
      screenLabel="Quit while exporting"
      actions={[
        cancel('Keep exporting'),
        { label: 'Quit and cancel the export', command: 'quit.confirm', variant: 'confirm', primary: true },
      ]}
    >
      {q.destination && (
        <span title={q.destination} className="truncate font-mono text-small text-fg-soft">
          {middleCut(q.destination, 64)}
        </span>
      )}
      {q.dropped && <ConfirmNote>{q.dropped}</ConfirmNote>}
    </ConfirmDialog>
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
    <ChangelogMarkdown>{notes}</ChangelogMarkdown>
  );
}

/** A newer release (NFR-DIST-02): its version and notes, installed only when asked, never during an export. */
export function UpdateDialog() {
  const open = useApp((s) => s.overlay === 'update');
  const update = useApp((s) => s.update);
  const exporting = useData((d) => d.exports.some(isActive));
  const running = useAppInfo(open)?.version;
  return (
    <ConfirmDialog
      overlay="update"
      when={!!update}
      title={update ? `Halid ${update.version} is out` : 'An update'}
      heading={<>Halid {update?.version} is out</>}
      width="w-[520px]"
      component="UpdateDialog"
      screenLabel="An update"
      actions={[
        cancel('Later'),
        { label: 'Install and restart', command: 'update.install', primary: true, disabled: exporting },
      ]}
    >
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
    </ConfirmDialog>
  );
}
