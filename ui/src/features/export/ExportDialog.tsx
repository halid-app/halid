import type { ExportPlan, FrameId, Offer } from '../../backend/contract.gen';
import { runCommand, type CommandId } from '../../commands';
import { useExportDialogRows } from '../../controls/live';
import { settingsLine } from '../../domain/exportJobs';
import { blockButton, blockText, existingText, frameNumber, NOTES, offerLabel, stateIn } from '../../domain/exportPlan';
import { frameRanges } from '../../domain/ranges';
import { STATE_LABELS } from '../../domain/states';
import { middleCut } from '../../domain/template';
import { keyLabel } from '../../keys/describe';
import { activeFrame, useApp } from '../../store/app';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { selectedFrames } from '../../store/selection';
import { Badge, Button, ButtonKey, Segmented } from '../../ui';
import { DetailControls } from '../controls/DetailControls';
import { closeDialog, DialogActions, DialogShell } from '../app/Dialog';

function ExportScope({ plan }: { plan: ExportPlan }) {
  const onScan = useApp((s) => s.screen === 'scan' || s.screen === 'detail');
  const active = useApp((s) => activeFrame(s));
  const selected = useApp((s) => (s.selection ? selectedFrames(s).length : 1));
  const frame = plan.scope.type === 'frame' ? plan.scope.frame : active;
  if (!onScan || !frame) return null;
  const options = [
    { value: 'roll', label: 'Whole roll' },
    // The selection, when there is one (FR-ROLL-03).
    { value: 'frame', label: selected > 1 ? `These ${selected} frames` : `This frame · ${frameNumber(frame)}` },
  ] as const;
  const shown = plan.scope.type === 'roll' ? 'roll' : 'frame';
  return (
    <div data-component="ExportScope" className="flex items-center gap-2.5">
      <span className="text-control text-fg-tertiary">Export</span>
      <Segmented
        size="lg"
        keyed
        options={options}
        value={shown}
        onChange={(v) => v !== shown && runCommand('export.switchScope')}
        optionClassName="hover:text-fg"
        aria-label="What to export"
      />
      <span className="font-mono text-hint text-fg-faint">{keyLabel('export.switchScope')} switches</span>
    </div>
  );
}

function FramesScope({ frames }: { frames: readonly FrameId[] }) {
  return (
    <div className="flex flex-col gap-1.5 rounded-control border border-selected px-3.5 py-3">
      <span className="text-body">Frames {frameRanges(frames.map(frameNumber))}</span>
      <span className="text-small text-fg-tertiary">Export with the current settings, whatever their states.</span>
    </div>
  );
}

function FrameScope({ n, plan }: { n: number; plan: ExportPlan }) {
  return (
    <div className="flex flex-col gap-1.5 rounded-control border border-selected px-3.5 py-3">
      <span className="text-body">
        Frame {n} · {STATE_LABELS[stateIn(plan, n)]}
      </span>
      <span className="text-small text-fg-tertiary">Exports with the current settings.</span>
    </div>
  );
}

/** The whole roll: the frames that aren't accepted (FR-LAB-12), and the skipped ones. */
function RollScope({ plan }: { plan: ExportPlan }) {
  const notAccepted = plan.corrected.length + plan.auto.length;
  const exportable = plan.accepted.length + notAccepted;
  return (
    <>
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
        exportable > 0 && (
          <div className="text-body text-fg-soft">
            {plan.skipped.length
              ? `The ${plan.accepted.length} frames that aren't skipped are all accepted.`
              : `All ${plan.accepted.length} frames are accepted.`}
          </div>
        )
      )}
      <div className="font-mono text-small text-fg-muted">
        {plan.skipped.length
          ? `Skipped: ${frameRanges(plan.skipped)} · only “Export all” includes them`
          : 'No skipped frames'}
      </div>
    </>
  );
}

/** How the library, the roll page and Review reach the Export tab's settings. */
function ExportSettingsLine({ plan }: { plan: ExportPlan }) {
  const open = useApp((s) => s.exportSettingsOpen);
  const rows = useExportDialogRows();
  // The preset chosen, first (FR-EXP-08): "Web, changed · JPEG 92 · …".
  const preset = useData((d) => {
    const chosen = d.preferences?.exportPreset;
    return chosen ? `${chosen}${d.presetChanged ? ', changed' : ''} · ` : '';
  });
  return (
    <>
      <div
        data-component="ExportSettingsLine"
        className="flex min-w-0 items-center gap-2.5 border-t border-well-line pt-3"
      >
        <Button
          id={IDS.exportSettings}
          size="24"
          aria-expanded={open}
          onClick={() => runCommand('export.toggleSettings')}
          className="focus:focus-ring"
        >
          <span className="font-mono text-caption text-fg-tertiary">{open ? '▾' : '▸'}</span>
          Settings
          <ButtonKey>{keyLabel('export.toggleSettings')}</ButtonKey>
        </Button>
        <span
          title="Your export settings — the same for every export, from any roll"
          className="min-w-0 truncate font-mono text-small text-fg-soft"
        >
          {preset}
          {settingsLine(plan.settings, plan.greyscale)}
        </span>
      </div>
      {open && (
        <div className="border-b border-well-line pt-1 pb-1.5">
          <DetailControls rows={rows} className="pt-0.75 pr-1 pb-1 pl-0.75" />
        </div>
      )}
    </>
  );
}

function ExportTarget({ plan }: { plan: ExportPlan }) {
  const dest = plan.destination ? `${plan.destination}/` : null;
  // The main offer's: its names are the ones listed.
  const existing = plan.offers[0] && !plan.blocked ? existingText(plan.offers[0], plan.settings.ifExists) : null;
  const names = plan.names;
  const first = names.length
    ? `${names.slice(0, 2).join(', ')}${names.length > 2 ? ', …' : ''}`
    : plan.blocked?.type === 'template'
      ? 'no file names until the template is fixed'
      : '—';
  const all = `${names.length} file${names.length === 1 ? '' : 's'}: ${names.slice(0, 40).join(', ')}${names.length > 40 ? ', …' : ''}`;
  return (
    <div data-component="ExportTarget" className="flex min-w-0 flex-col gap-1 font-mono text-small">
      <span title={dest ?? 'No folder chosen'} className="truncate text-fg-secondary">
        → {dest ? middleCut(dest, 64) : 'no folder chosen'}
      </span>
      <span title={names.length ? all : undefined} className="truncate pl-4 text-fg-muted">
        {first}
      </span>
      {existing && (
        <span data-component="ExportExisting" className="pl-4 text-pretty text-fg">
          {existing}
        </span>
      )}
    </div>
  );
}

function ExportBlocked({ plan }: { plan: ExportPlan }) {
  const block = plan.blocked;
  if (!block) return null;
  const button = blockButton(block);
  return (
    <div
      data-component="ExportBlocked"
      className="flex items-center gap-3 rounded-control border border-dashed border-blocked px-3 py-2.5"
    >
      <span className="flex-1 text-control leading-[1.45] text-pretty wrap-anywhere text-fg">
        {blockText(block, plan.settings)}
      </span>
      {button && (
        <Button
          id={IDS.exportFix}
          size="28"
          onClick={() => runCommand('export.fix')}
          className="border-blocked focus:focus-ring"
        >
          {button}
          {/* It has the focus, and the export's own ↵ can't run: the button takes it. */}
          <ButtonKey>{keyLabel('native.activate', ['button'])}</ButtonKey>
        </Button>
      )}
    </div>
  );
}

/** The offers after the main one: the roll's wider choices. */
const OFFER_COMMANDS: Record<Offer['offer']['type'], CommandId> = {
  accepted: 'export.start',
  notSkipped: 'export.notSkipped',
  all: 'export.all',
  frame: 'export.start',
  frames: 'export.start',
};

function OfferButton({ offer, plan, command }: { offer: Offer; plan: ExportPlan; command: CommandId }) {
  return (
    <Button size="30" className="px-3" onClick={() => runCommand(command)}>
      {offerLabel(offer, plan)}
      <ButtonKey>{keyLabel(command)}</ButtonKey>
    </Button>
  );
}

/** Export (§6.9): the core's plan (FR-LAB-12); a job joins the queue when Export is pressed. */
export function ExportDialog() {
  const plan = useApp((s) => s.exportPlan);
  const roll = useData((d) => (plan ? d.rolls[plan.roll] : undefined));
  // The library exports a roll's pick: it says so.
  const fromLibrary = useApp((s) => s.screen === 'library');
  if (!plan) return null;
  const [main, ...others] = plan.offers;
  const blocked = !!plan.blocked || !main;
  const frame = plan.scope.type === 'frame' ? frameNumber(plan.scope.frame) : null;
  return (
    <DialogShell
      overlay="export"
      when={!!roll}
      title={`Export ${roll?.name}`}
      focusId={plan.blocked && blockButton(plan.blocked) ? IDS.exportFix : IDS.dialogPrimary.export}
      screenLabel="Export dialog"
      className="flex w-export-dialog max-w-full flex-col overflow-auto rounded-dialog border border-line bg-panel"
    >
      <div className="flex flex-col gap-1.5 px-6 pt-5.5">
        <span className="text-dialog-title font-semibold">Export {roll?.name}</span>
        <span className="font-mono text-small text-fg-tertiary">
          Scan {plan.scanNumber} · {plan.variantName}
          {plan.pick && fromLibrary ? ' · the roll’s pick' : ''}
        </span>
      </div>
      <div className="flex flex-col gap-3 px-6 py-4.5">
        <ExportScope plan={plan} />
        {plan.scope.type === 'frames' ? (
          <FramesScope frames={plan.scope.frames} />
        ) : frame !== null ? (
          <FrameScope n={frame} plan={plan} />
        ) : (
          <RollScope plan={plan} />
        )}
        <ExportSettingsLine plan={plan} />
        <ExportTarget plan={plan} />
        <ExportBlocked plan={plan} />
      </div>
      <DialogActions className="border-t border-well-line px-6 pt-3.5 pb-5">
        {plan.note && <span className="mr-auto self-center text-control text-fg">{NOTES[plan.note]}</span>}
        <Button variant="ghost" size="30" className="px-3" onClick={closeDialog}>
          Cancel
        </Button>
        {!plan.blocked &&
          others.map((o) => (
            <OfferButton key={o.offer.type} offer={o} plan={plan} command={OFFER_COMMANDS[o.offer.type]} />
          ))}
        <Button
          id={IDS.dialogPrimary.export}
          variant={blocked ? 'outline' : 'primary'}
          size="30"
          className="focus:focus-ring disabled:text-fg-faint"
          disabled={blocked}
          onClick={() => runCommand('export.start')}
        >
          {main ? offerLabel(main, plan) : 'Export'}
          {!blocked && <ButtonKey>{keyLabel('export.start')}</ButtonKey>}
        </Button>
      </DialogActions>
    </DialogShell>
  );
}
