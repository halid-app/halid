import type { ExportPlan, FrameId } from '../../backend/contract.gen';
import { runCommand } from '../../commands';
import { useExportDialogRows } from '../../controls/live';
import { settingsLine } from '../../domain/exportJobs';
import { blockButton, blockText, frameNumber, NOTES, offerLabel, stateIn } from '../../domain/exportPlan';
import { frameRanges } from '../../domain/ranges';
import { STATE_LABELS } from '../../domain/states';
import { middleCut } from '../../domain/template';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { activeFrame, useApp } from '../../store/app';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { selectedFrames } from '../../store/selection';
import { Badge, Button, ButtonKey } from '../atoms';
import { DetailControls } from './DetailControls';
import { DialogActions, DialogShell } from './Dialog';

/** "Export" and Whole roll / This frame · 16, on Review and Edit (`F` switches). */
function ExportScope({ plan }: { plan: ExportPlan }) {
  const onScan = useApp((s) => s.screen === 'scan' || s.screen === 'detail');
  const active = useApp((s) => activeFrame(s));
  const selected = useApp((s) => (s.selection ? selectedFrames(s).length : 1));
  const frame = plan.scope.type === 'frame' ? plan.scope.frame : active;
  if (!onScan || !frame) return null;
  const options = [
    { scope: 'roll', label: 'Whole roll' },
    // The selection, when there is one (FR-ROLL-03).
    { scope: 'frame', label: selected > 1 ? `These ${selected} frames` : `This frame · ${frameNumber(frame)}` },
  ] as const;
  const shown = plan.scope.type === 'roll' ? 'roll' : 'frame';
  return (
    <div data-component="ExportScope" className="flex items-center gap-2.5">
      <span className="text-[12.5px] text-fg-tertiary">Export</span>
      <div role="group" aria-label="What to export" className="flex gap-0.5 rounded-control border border-line p-0.5">
        {options.map((o) => (
          <button
            key={o.scope}
            type="button"
            tabIndex={-1}
            aria-pressed={shown === o.scope}
            onClick={() => shown !== o.scope && runCommand('export.switchScope')}
            className={cn(
              'h-6 rounded-[2px] px-2.5 text-small',
              shown === o.scope ? 'bg-selected text-fg' : 'text-fg-muted hover:text-fg',
            )}
          >
            {o.label}
          </button>
        ))}
      </div>
      <span className="font-mono text-[10.5px] text-fg-faint">{keyLabel('export.switchScope')} switches</span>
    </div>
  );
}

/** The selected frames: which, and that they export whatever their states. */
function FramesScope({ frames }: { frames: readonly FrameId[] }) {
  return (
    <div className="flex flex-col gap-1.5 rounded-control border border-selected px-3.5 py-3">
      <span className="text-body">Frames {frameRanges(frames.map(frameNumber))}</span>
      <span className="text-small text-fg-tertiary">Export with the current settings, whatever their states.</span>
    </div>
  );
}

/** One frame: its state, and that it exports whatever its state. */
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

/**
 * v7's ExportSettingsLine: Settings ▸ (`S`) and the settings in one line;
 * open, the Export tab's settings themselves. This is how the library, the
 * roll page and Review reach them.
 */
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
          size="sm"
          aria-expanded={open}
          onClick={() => runCommand('export.toggleSettings')}
          className="h-6 px-2.5 focus:focus-ring"
        >
          <span className="font-mono text-[11px] text-fg-tertiary">{open ? '▾' : '▸'}</span>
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
          <DetailControls rows={rows} className="pt-[3px] pr-1 pb-1 pl-[3px]" />
        </div>
      )}
    </>
  );
}

/** v7's ExportTarget: where the files go, and their first names. */
function ExportTarget({ plan }: { plan: ExportPlan }) {
  const dest = plan.destination ? `${plan.destination}/` : null;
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
    </div>
  );
}

/** v7's ExportBlocked: what stops it, and what fixes it (↵ and A press it). */
function ExportBlocked({ plan }: { plan: ExportPlan }) {
  const block = plan.blocked;
  if (!block) return null;
  const button = blockButton(block);
  return (
    <div
      data-component="ExportBlocked"
      className="flex items-center gap-3 rounded-control border border-dashed border-blocked px-3 py-2.5"
    >
      <span className="flex-1 text-[12.5px] leading-[1.45] text-pretty wrap-anywhere text-fg">
        {blockText(block, plan.settings)}
      </span>
      {button && (
        <Button
          id={IDS.exportFix}
          size="md"
          onClick={() => runCommand('export.accepted')}
          className="border-blocked focus:focus-ring"
        >
          {button}
          <ButtonKey>{keyLabel('export.accepted')}</ButtonKey>
        </Button>
      )}
    </div>
  );
}

/**
 * Export (Ctrl E; §6.9, v7): the core's plan (FR-LAB-12) for the whole roll
 * or the frame on show, the settings it uses, where the files go and their
 * names, or what stops it. A job joins the queue when Export is pressed.
 */
export function ExportDialog() {
  const open = useApp((s) => s.overlay === 'export');
  const plan = useApp((s) => s.exportPlan);
  const roll = useData((d) => (plan ? d.rolls[plan.roll] : undefined));
  // The library exports a roll's pick: it says so (v7).
  const fromLibrary = useApp((s) => s.screen === 'library');
  const close = () => runCommand('dialog.close');
  if (!plan) return null;
  const [main, other] = plan.offers;
  const blocked = !!plan.blocked || !main;
  const frame = plan.scope.type === 'frame' ? frameNumber(plan.scope.frame) : null;
  return (
    <DialogShell
      open={open && !!roll}
      onClose={close}
      title={`Export ${roll?.name}`}
      focusId={plan.blocked && blockButton(plan.blocked) ? IDS.exportFix : IDS.dialogPrimary.export}
      screenLabel="Export dialog"
      className="flex w-export-dialog max-w-full flex-col overflow-auto rounded-dialog border border-line bg-panel"
    >
      <div className="flex flex-col gap-1.5 px-6 pt-[22px]">
        <span className="text-[16px] font-semibold">Export {roll?.name}</span>
        <span className="font-mono text-small text-fg-tertiary">
          Scan {plan.scanNumber} · {plan.variantName}
          {plan.pick && fromLibrary ? ' · the roll’s pick' : ''}
        </span>
      </div>
      <div className="flex flex-col gap-3 px-6 py-[18px]">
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
        {plan.note && <span className="mr-auto self-center text-[12.5px] text-fg">{NOTES[plan.note]}</span>}
        <Button variant="ghost" size="lg" className="px-3" onClick={close}>
          Cancel
        </Button>
        {other && !plan.blocked && (
          <Button size="lg" className="px-3" onClick={() => runCommand('export.all')}>
            {offerLabel(other, plan)}
          </Button>
        )}
        <Button
          id={IDS.dialogPrimary.export}
          variant={blocked ? 'outline' : 'primary'}
          size="lg"
          className="focus:focus-ring disabled:text-fg-faint"
          disabled={blocked}
          onClick={() => runCommand('export.accepted')}
        >
          {main ? offerLabel(main, plan) : 'Export'}
        </Button>
      </DialogActions>
    </DialogShell>
  );
}
