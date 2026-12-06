import { useContext, useEffect, type MouseEvent } from 'react';
import { commandTitle, invocation, runCommand, type CommandId } from '../../commands';
import { useSidebarTabs } from '../../controls/live';
import type { SidebarTabView } from '../../controls/sidebar';
import { stripInfo } from '../../domain/ranges';
import { recipeSteps } from '../../domain/recipes';
import { correctionCommand } from '../../domain/steps';
import type { DetailTab } from '../../domain/types';
import { bindingsFor, keyLabel } from '../../keys/describe';
import { stateScopes, type Scope } from '../../keys/scopes';
import { cn } from '../../lib/cn';
import { drag } from '../../lib/drag';
import { useApp } from '../../store/app';
import { preferences, useData } from '../../store/data';
import { SIDEBAR } from '../../store/persist';
import { useActive, useActiveHistogram, useFrame, useOpen, useOpenStates } from '../../store/hooks';
import { Button, ButtonKey, CapsLabel, RollNavigator } from '../../ui';
import { ExposureHint, ExposureReadout } from './ExposureReadout';
import { FrameHeading } from './FrameHeading';
import { Histogram } from './Histogram';
import { LevelsHistogram } from './LevelsHistogram';
import { StepReadoutLarge } from './StepReadoutLarge';
import { ClipLegend } from './ClipOverlay';
import { DetailControls } from '../controls/DetailControls';
import { ZoomSlot } from './zoomSlot';

const app = () => useApp.getState();

/** Its left edge: drag between 320 and 560 px, double-click for 380. */
function SidebarResizeHandle() {
  const down = (e: MouseEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    drag((ev) => app().setSidebarWidth(window.innerWidth - ev.clientX));
  };
  return (
    <div
      data-component="SidebarResizeHandle"
      title={`Drag to resize · double-click to reset · ${keyLabel('edit.toggleSidebar')} hides`}
      onMouseDown={down}
      onDoubleClick={() => app().setSidebarWidth(SIDEBAR.default)}
      className="absolute inset-y-0 -left-1 z-[6] flex w-2 cursor-col-resize justify-center hover:bg-white/[.03]"
    >
      <div className="h-full w-px bg-line-subtle" />
    </div>
  );
}

/** The clipping legend's two lines, and the gap above them. */
const CLIP_LEGEND = 44;

/** On the Levels tab, the density with the points on it; with the clipping warnings on, their legend. */
function SidebarHistogram({ tab }: { tab: DetailTab }) {
  const { hist } = useActiveHistogram();
  const frame = useFrame(useActive().id);
  const bw = useOpen()?.variant.meta.filmType === 'bw';
  const clipping = useApp((s) => s.clipping && (!s.mode || s.mode.kind === 'neutral'));
  const levels = tab === 'Levels';
  return (
    <div
      data-component="SidebarHistogram"
      className={cn(
        'flex min-w-0 flex-none flex-col gap-2 overflow-hidden border-t border-line-subtle px-4.5 py-2.5',
        // A short window (200% on a laptop) gives its room to the tab's controls; Levels' is its own.
        !levels && '[@media(max-height:639px)]:hidden',
      )}
      // The legend takes its own room under the parade: the Levels view has it to spare.
      style={{ height: levels ? (bw ? 96 : 150) : 118 + (clipping ? CLIP_LEGEND : 0) }}
    >
      {levels ? (
        <LevelsHistogram stats={frame?.stats} locked={!!frame?.edit.levels} />
      ) : (
        <Histogram h={hist} bw={bw} className="flex-1" />
      )}
      {clipping && <ClipLegend lo={hist.lo} hi={hist.hi} />}
    </div>
  );
}

function Tabs({ tabs, tab }: { tabs: SidebarTabView[]; tab: DetailTab }) {
  return (
    <div className="flex min-w-0 flex-wrap justify-between gap-x-2.5 gap-y-0.5" role="tablist">
      {tabs.map((t) => (
        <button
          key={t.tab}
          type="button"
          role="tab"
          aria-selected={t.tab === tab}
          onClick={() => runCommand('edit.tab', { tab: t.tab })}
          className={cn(
            'flex h-tab min-w-max flex-none items-center justify-center gap-1 border-0 border-b-2 bg-transparent px-1.5 text-small hover:text-fg',
            // Neutral: orange is for focus, primary actions and changed values (DESIGN.md), as the dot is.
            t.tab === tab ? 'border-fg text-fg' : 'border-transparent text-fg-tertiary',
          )}
        >
          <span className="font-mono text-micro text-fg-tertiary">
            {keyLabel(invocation('edit.tab', { tab: t.tab }))}
          </span>
          {t.tab}
          <span className={cn('size-1 rounded-full', t.changed ? 'bg-accent' : 'bg-transparent')} />
        </button>
      ))}
    </div>
  );
}

/** The variant's recipe, which the steps sit on (FR-ADJ-06). */
function LabRecipe() {
  const open = useOpen();
  const steps = useData((d) => preferences(d).steps);
  const recipe = open?.variant.recipe;
  return (
    <div data-component="LabRecipe" className="flex min-w-0 items-center gap-2 px-0.5">
      <CapsLabel as="span" className="flex-none">
        RECIPE
      </CapsLabel>
      <span
        className="min-w-0 flex-1 truncate text-small text-fg-secondary"
        title={recipe ? `Under these steps: ${recipeSteps(recipe, open.variant.meta.filmType, steps)}` : undefined}
      >
        {recipe ? `${recipe.name} · under these steps` : 'None'}
      </span>
      <Button
        size="20"
        title={commandTitle('recipes.save')}
        onClick={() => runCommand('recipes.save')}
        data-ctl="saveRecipe"
        data-key-scope="controls"
        className="focus-visible:focus-ring"
      >
        Save as recipe…
      </Button>
    </div>
  );
}

function LabTab() {
  const open = useOpen();
  const frame = useFrame(useActive().id);
  const steps = useData((d) => preferences(d).steps);
  if (!open || !frame) return null;
  return (
    <div className="flex min-w-0 flex-col gap-2.5">
      <StepReadoutLarge
        film={open.variant.meta.filmType}
        steps={frame.steps}
        keyOf={(k, direction) => keyLabel(correctionCommand(k, direction), ['edit'])}
        // On the keypad preset the buttons print "7", not "Num 7": they're narrow.
        capOf={(key) => key.replace(/^Num /, '')}
        onStep={(k, direction) => runCommand(correctionCommand(k, direction))}
        invert={{ density: steps.invertDensity, color: steps.invertColor }}
        onPickNeutral={() => runCommand('edit.pickNeutral')}
        onResetColour={() => runCommand('edit.resetColour')}
        pickNeutralKey={keyLabel('edit.pickNeutral', ['edit'])}
        resetColourKey={keyLabel('edit.resetColour', ['edit'])}
      />
      <LabRecipe />
    </div>
  );
}

/** The name the template gives the frame on show, asked again when it could change. */
function useNamePreview(on: boolean) {
  const { id } = useActive();
  const v = useData((d) => d.preferenceValues);
  useEffect(() => {
    if (on) void app().refreshNamePreview();
  }, [on, id, v.exportTemplate, v.exportFormat, v.exportDestination, v.exportFolder]);
}

function SidebarControls({ tabs, tab }: { tabs: SidebarTabView[]; tab: DetailTab }) {
  const view = tabs.find((t) => t.tab === tab);
  useNamePreview(tab === 'Export');
  return (
    <div data-component="SidebarControls" className="flex min-h-0 min-w-0 flex-1 flex-col border-t border-line-subtle">
      {/* The tabs stay in sight: only the tab's controls scroll. */}
      <div className="mx-4.5 flex min-w-0 flex-none flex-col items-stretch gap-1.5 border-b border-line-subtle pt-2.5 pb-1.5">
        <Tabs tabs={tabs} tab={tab} />
        {tab !== 'Lab' && (
          <span
            data-component="TabDiff"
            title={view?.diff}
            className={cn(
              'min-w-0 truncate font-mono text-caption font-medium',
              view?.diff ? 'text-accent' : 'text-fg-faint',
            )}
          >
            {view?.diff}
          </span>
        )}
      </div>
      <div data-ctl-panel className="flex min-h-0 min-w-0 flex-1 flex-col overflow-auto px-4.5 pt-2.5 pb-3">
        {tab === 'Lab' ? (
          <LabTab />
        ) : (
          <DetailControls rows={view?.rows ?? []} className="min-h-0 flex-1 pt-0.75 pr-1 pb-1 pl-0.75" />
        )}
      </div>
    </div>
  );
}

/** The frame panel's actions, each its command's, named short for the room: the title says it whole. */
const FRAME_BUTTONS: readonly { label: string; command: CommandId; primary?: boolean }[] = [
  { label: 'Accept', command: 'frame.accept', primary: true },
  { label: 'Prev steps', command: 'frame.copyPrevious' },
  { label: 'Skip', command: 'frame.skip' },
  { label: 'Reset', command: 'frame.reset' },
];

/** Pinned at the bottom on every tab. */
function SidebarFrame() {
  const open = useOpen();
  const { index: active, id } = useActive();
  const frame = useFrame(id);
  const states = useOpenStates();
  // Selected in Review, changed here: a paste or Sync selection goes to them all (FR-ROLL-03).
  const { hist, verdict, rendered } = useActiveHistogram();
  // A button is live where its key is: in a mode, ↵ and ⌫ are the mode's.
  const scopes = useApp((s) => stateScopes(s).join(' ')).split(' ') as Scope[];
  const { setSlot } = useContext(ZoomSlot);
  if (!open || !frame) return null;
  const per = open.framesPerStrip;
  const corners = frame.edit.geometry.corners?.origin;
  return (
    <div
      data-component="SidebarFrame"
      className="flex min-w-0 flex-none flex-col gap-2.25 border-t border-line-subtle bg-frame-panel px-4.5 pt-3 pb-3.5"
    >
      <div className="flex flex-wrap items-center gap-2">
        <FrameHeading frame={frame} />
        <div className="flex-1" />
        <span className="font-mono text-hint font-medium text-fg-tertiary">
          {stripInfo(states.length, per, active)}
        </span>
      </div>
      <div className="flex min-w-0 items-baseline gap-2.5">
        <ExposureReadout ev={rendered ? hist.ev : null} verdict={verdict} />
        <div className="flex-1" />
        {corners && (
          <span className="font-mono text-badge font-medium tracking-[.06em] whitespace-nowrap text-fg-muted">
            CORNERS {corners === 'placed' ? 'PLACED' : 'DETECTED'}
          </span>
        )}
      </div>
      {/* The hint keeps some room: the zoom's progress gives way first. */}
      <div className="-mt-1.5 flex min-w-0 items-center gap-2.5">
        <div className="min-w-0 shrink-0 grow basis-24">
          <ExposureHint verdict={verdict} />
        </div>
        <div ref={setSlot} className="flex min-w-0 justify-end" />
      </div>
      <RollNavigator states={states} per={per} active={active} onGo={app().go} height={24} />
      <div className="grid grid-cols-[1.4fr_1fr_1fr_1fr] gap-1.5">
        {FRAME_BUTTONS.map(({ label, command, primary }) => (
          <Button
            key={command}
            variant={primary ? 'primary' : 'outline'}
            size="30"
            title={commandTitle(command)}
            disabled={!bindingsFor([command], { scopes }).length}
            className={cn('px-0', primary ? 'text-small' : 'text-meta')}
            onClick={() => runCommand(command)}
          >
            {label} <ButtonKey>{keyLabel(command)}</ButtonKey>
          </Button>
        ))}
      </div>
    </div>
  );
}

/** Edit's sidebar (SPEC §10.2). */
export function EditSidebar() {
  const tabs = useSidebarTabs();
  const tab = useApp((s) => s.detailTab);
  const { width, hidden } = useApp((s) => s.sidebar);
  if (hidden || !tabs) return null;
  return (
    <div
      data-component="EditSidebar"
      className="relative flex min-h-0 flex-none flex-col border-l border-line-subtle bg-app"
      style={{ width }}
    >
      <SidebarResizeHandle />
      <SidebarHistogram tab={tab} />
      <SidebarControls tabs={tabs} tab={tab} />
      <SidebarFrame />
    </div>
  );
}
