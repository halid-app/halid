import { useEffect, type MouseEvent } from 'react';
import { commandTitle, invocation, runCommand } from '../../commands';
import { correctionCommand } from '../../commands/frame';
import { useSidebarTabs } from '../../controls/live';
import type { SidebarTabView } from '../../controls/sidebar';
import { recipeSteps } from '../../domain/recipes';
import type { DetailTab } from '../../domain/types';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { preferences, useData } from '../../store/data';
import { SIDEBAR } from '../../store/persist';
import { checkCrop } from '../../domain/states';
import { useActive, useFrame, useOpen, useOpenStates } from '../../store/hooks';
import { Button, CheckCropNote, FrameProblemNote, RawMissingNote, StateBadge } from '../atoms';
import { ExposureReadout, Histogram, LevelsHistogram, RollNavigator, StepReadoutLarge } from '../molecules';
import { ClipLegend } from '../molecules/ClipOverlay';
import { DetailControls } from './DetailControls';
import { stripInfo, useActiveHistogram } from './ReviewBar';

const app = () => useApp.getState();

/** Its left edge: drag between 320 and 560 px, double-click for 380. */
function SidebarResizeHandle() {
  const down = (e: MouseEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    const move = (ev: globalThis.MouseEvent) => app().setSidebarWidth(window.innerWidth - ev.clientX);
    const up = () => {
      window.removeEventListener('mousemove', move);
      window.removeEventListener('mouseup', up);
    };
    window.addEventListener('mousemove', move);
    window.addEventListener('mouseup', up);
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

/**
 * The histogram, or on the Levels tab the density with the points drawn on
 * it; and with the clipping warnings on, what their patterns mean.
 */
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
        'flex min-w-0 flex-none flex-col gap-2 overflow-hidden border-t border-line-subtle px-[18px] py-2.5',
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
            t.tab === tab ? 'border-accent text-fg' : 'border-transparent text-fg-muted',
          )}
        >
          <span className="font-mono text-[10px] text-fg-faint">
            {keyLabel(invocation('edit.tab', { tab: t.tab }))}
          </span>
          {t.tab}
          <span className={cn('size-1 rounded-full', t.changed ? 'bg-accent' : 'bg-transparent')} />
        </button>
      ))}
    </div>
  );
}

const small =
  'h-5 flex-none rounded-control border border-line-strong bg-transparent px-[7px] text-[11px] text-fg hover:bg-press focus-visible:focus-ring';

/**
 * Under the steps: the variant's recipe, which they sit on (FR-ADJ-06),
 * and keeping these steps as one.
 */
function LabRecipe() {
  const open = useOpen();
  const steps = useData((d) => preferences(d).steps);
  const recipe = open?.variant.recipe;
  return (
    <div data-component="LabRecipe" className="flex min-w-0 items-center gap-2 px-0.5">
      <span className="flex-none font-mono text-[9.5px] font-semibold tracking-[.12em] text-fg-muted">RECIPE</span>
      <span
        className="min-w-0 flex-1 truncate text-small text-fg-secondary"
        title={recipe ? `Under these steps: ${recipeSteps(recipe, open.variant.meta.filmType, steps)}` : undefined}
      >
        {recipe ? `${recipe.name} · under these steps` : 'None'}
      </span>
      <button
        type="button"
        title={commandTitle('recipes.save')}
        onClick={() => runCommand('recipes.save')}
        className={small}
      >
        Save as recipe…
      </button>
    </div>
  );
}

/** The Lab tab: the steps, with their keys, and the recipe under them. */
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
      />
      <LabRecipe />
    </div>
  );
}

/**
 * On the Export tab, the name the template gives the frame on show and
 * where it would go, asked again when either could change.
 */
function useNamePreview(on: boolean) {
  const { id } = useActive();
  const v = useData((d) => d.preferenceValues);
  useEffect(() => {
    if (on) void app().refreshNamePreview();
  }, [on, id, v.exportTemplate, v.exportFormat, v.exportDestination, v.exportFolder]);
}

/** The tabs, what's changed on this one, and its controls. */
function SidebarControls({ tabs, tab }: { tabs: SidebarTabView[]; tab: DetailTab }) {
  const view = tabs.find((t) => t.tab === tab);
  useNamePreview(tab === 'Export');
  return (
    <div
      data-component="SidebarControls"
      className="flex min-h-0 min-w-0 flex-1 flex-col gap-2.5 overflow-auto border-t border-line-subtle px-[18px] pt-2.5 pb-3"
    >
      <div className="flex min-w-0 flex-none flex-col items-stretch gap-1.5 border-b border-line-subtle pb-1.5">
        <Tabs tabs={tabs} tab={tab} />
        {tab !== 'Lab' && (
          <span
            data-component="TabDiff"
            title={view?.diff}
            className={cn(
              'min-w-0 truncate font-mono text-[11px] font-medium',
              view?.diff ? 'text-accent' : 'text-fg-faint',
            )}
          >
            {view?.diff}
          </span>
        )}
      </div>
      {tab === 'Lab' ? (
        <LabTab />
      ) : (
        <DetailControls rows={view?.rows ?? []} className="min-h-0 flex-1 pt-[3px] pr-1 pb-1 pl-[3px]" />
      )}
    </div>
  );
}

/** Pinned at the bottom on every tab: the frame, its exposure, the roll, and Accept / Prev / Skip / Auto. */
function SidebarFrame() {
  const open = useOpen();
  const { index: active, id } = useActive();
  const frame = useFrame(id);
  const states = useOpenStates();
  const { hist, verdict, rendered } = useActiveHistogram();
  if (!open || !frame) return null;
  const per = open.framesPerStrip;
  const corners = frame.edit.geometry.corners?.origin;
  return (
    <div
      data-component="SidebarFrame"
      className="flex min-w-0 flex-none flex-col gap-[9px] border-t border-line-subtle bg-frame-panel px-[18px] pt-3 pb-3.5"
    >
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-mono text-[10.5px] font-medium tracking-[.08em] text-fg-muted">FRAME</span>
        <span className="font-mono text-[22px] leading-none font-medium text-fg">{frame.index}</span>
        <StateBadge edit={frame.edit} />
        {frame.missing && <RawMissingNote />}
        {frame.problem && <FrameProblemNote problem={frame.problem} />}
        {checkCrop(frame.edit) && <CheckCropNote />}
        <div className="flex-1" />
        <span className="font-mono text-[10.5px] font-medium text-fg-muted">
          {stripInfo(states.length, per, active)}
        </span>
      </div>
      <div className="flex min-w-0 items-baseline gap-2.5">
        <ExposureReadout ev={rendered ? hist.ev : null} verdict={verdict} />
        <div className="flex-1" />
        {corners && (
          <span className="font-mono text-[9.5px] font-medium tracking-[.06em] whitespace-nowrap text-fg-muted">
            CORNERS {corners === 'placed' ? 'PLACED' : 'DETECTED'}
          </span>
        )}
      </div>
      <RollNavigator states={states} per={per} active={active} onGo={app().go} height={24} />
      <div className="grid grid-cols-[1.4fr_1fr_1fr_1fr] gap-1.5">
        <Button variant="primary" size="lg" className="px-0 text-small" onClick={() => runCommand('frame.accept')}>
          Accept {keyLabel('frame.accept')}
        </Button>
        <Button size="lg" className="px-0 text-[11.5px]" onClick={() => runCommand('frame.copyPrevious')}>
          Prev {keyLabel('frame.copyPrevious')}
        </Button>
        <Button size="lg" className="px-0 text-[11.5px]" onClick={() => runCommand('frame.skip')}>
          Skip {keyLabel('frame.skip')}
        </Button>
        <Button size="lg" className="px-0 text-[11.5px]" onClick={() => runCommand('frame.reset')}>
          Auto {keyLabel('frame.reset')}
        </Button>
      </div>
    </div>
  );
}

/**
 * Edit's sidebar (SPEC §10.2, the v6 handoff): the histogram, the tabs and
 * their controls, and the frame panel pinned at the bottom. Resizable,
 * and hidden with `Ctrl B`.
 */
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
