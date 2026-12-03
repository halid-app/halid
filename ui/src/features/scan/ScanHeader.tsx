import { commandTitle, runCommand } from '../../commands';
import { analysisProblem } from '../../domain/problems';
import { recipeSteps } from '../../domain/recipes';
import { acceptedText, stateCounts } from '../../domain/states';
import { PROCESS_LABELS } from '../../domain/stocks';
import { REVIEW_MODES, SURROUNDS } from '../../domain/types';
import { keyLabel } from '../../keys/describe';
import { SCREEN_SCOPES } from '../../keys/scopes';
import { surroundOf, useApp } from '../../store/app';
import { preferences, useData } from '../../store/data';
import { useCurRoll, useOpen, useOpenStates, useScans } from '../../store/hooks';
import { Badge } from '../../ui';
import { Readout } from './Readout';
import { cn } from '../../lib/cn';
import { useInnerSize } from '../../lib/size';
import { Fragment, useLayoutEffect, useRef, useState, type ReactNode } from 'react';

const LEVELS = {
  roll: {
    label: 'Roll',
    tip: 'Auto levels from the whole roll, so its frames match. The roll page can set them per frame.',
  },
  frame: {
    label: 'Frame',
    tip: 'Auto levels from each frame on its own. The roll page can set them from the whole roll.',
  },
} as const;

/** A note beside the scan's name: a badge, or one of its own. */
interface ScanNote {
  label: string;
  tip: string;
  tone?: 'bright' | 'fallback';
  component?: string;
  badge?: (tip: string, label: string) => ReactNode;
}

/** The roll's name, the scan's details and its notes, as readouts. The details drop first, whole, as the window narrows; with no room for the notes, one "N NOTES" badge says them in its tip, and only then does the name shorten (§10). */
function ScanTitle({
  name,
  details,
  notes,
}: {
  name: string;
  details: ReactNode;
  notes: readonly (ScanNote | false | null | undefined | '')[];
}) {
  const shown = notes.filter((n): n is ScanNote => !!n);
  const key = shown.map((n) => n.label).join(' ');
  const [zone, setZone] = useState<HTMLElement | null>(null);
  const row = useRef<HTMLDivElement>(null);
  // Read again whenever the room the other readouts leave changes.
  const { width } = useInnerSize(zone);
  // The notes' width whole, once per set of them: folded, they aren't there to measure.
  const [whole, setWhole] = useState<{ key: string; width: number } | null>(null);
  const [fold, setFold] = useState(false);
  useLayoutEffect(() => {
    if (!zone) return;
    const need = row.current ? row.current.offsetWidth : whole?.key === key ? whole.width : null;
    if (need === null) return setFold(false);
    if (row.current && whole?.key !== key) setWhole({ key, width: need });
    setFold(need > zone.clientWidth);
  }, [zone, width, key, whole, fold]);
  return (
    <>
      <Readout
        label="Roll"
        title={name}
        className={cn('border-l-0 pl-1', fold && 'flex-[0_1_auto]')}
        valueClassName="font-semibold text-fg"
      >
        <span className={cn(fold && 'min-w-0 truncate')}>{name}</span>
      </Readout>
      {details}
      <Readout
        label="Notes"
        className={fold ? 'flex-[1_0_auto]' : 'flex-[1_1_0]'}
        valueClassName="overflow-hidden"
        valueRef={setZone}
      >
        {shown.length === 0 && <span className="text-fg-faint">—</span>}
        {!fold && shown.length > 0 && (
          <div ref={row} className="flex w-max flex-none items-center gap-2">
            {shown.map((n) =>
              n.badge ? (
                <Fragment key={n.label}>{n.badge(n.tip, n.label)}</Fragment>
              ) : (
                <Badge key={n.label} data-component={n.component} tone={n.tone} size="md" title={n.tip}>
                  {n.label}
                </Badge>
              ),
            )}
          </div>
        )}
        {fold && (
          <Badge size="md" data-part="notes" title={shown.map((n) => `${n.label}: ${n.tip}`).join('\n')}>
            {shown.length} {shown.length > 1 ? 'NOTES' : 'NOTE'}
          </Badge>
        )}
      </Readout>
    </>
  );
}

/** Review/Edit header (44px). */
export function ScanHeader() {
  const roll = useCurRoll();
  const open = useOpen();
  const cpuFallback = useData((d) => d.preview.fallback);
  const convention = useData((d) => preferences(d).steps);
  const scans = useScans(roll);
  const states = useOpenStates();
  const screen = useApp((s) => s.screen);
  const reviewMode = useApp((s) => s.reviewMode);
  const surround = useApp(surroundOf);
  const detail = screen === 'detail';
  const scan = scans.find((s) => s.id === open?.scan.id);
  if (!roll || !open || !scan) return null;
  const view = detail ? 'detail' : 'scan';
  return (
    <div
      data-component="ScanHeader"
      className="flex h-header flex-none items-stretch overflow-hidden border-b border-line-subtle pr-3 text-control whitespace-nowrap text-fg-secondary"
    >
      {/* A header's buttons are clicked; their keys do the rest (SPEC FR-KEY-10). */}
      <button
        type="button"
        tabIndex={-1}
        title={`Back (${keyLabel('nav.up')})`}
        onClick={() => runCommand('nav.up')}
        className="w-9 flex-none text-heading font-normal text-fg-secondary hover:text-fg"
      >
        ‹
      </button>
      <ScanTitle
        name={roll.name}
        details={
          <>
            <Readout label="Stock" className="max-lg:hidden">
              {roll.stock?.name ?? 'No stock'}
            </Readout>
            <Readout label="Scan" className="max-lg:hidden">
              {scan.name} · {open.variant.meta.name}
            </Readout>
            <Readout label="Process" valueClassName="font-mono text-small">
              {PROCESS_LABELS[open.variant.meta.filmType]}
            </Readout>
            <Readout label="Levels" title={LEVELS[open.variant.levels.mode].tip} className="max-xl:hidden">
              {LEVELS[open.variant.levels.mode].label}
            </Readout>
          </>
        }
        notes={[
          scan.flat === 'none' && {
            label: 'NO FLAT-FIELD',
            tip: 'This scan has no flat-field: the guide says why it helps, and how to shoot one',
            badge: (tip: string) => (
              // What it means, and how to shoot one: the guide (FR-IMP-06).
              <button
                type="button"
                tabIndex={-1}
                data-part="no-flat"
                title={tip}
                onClick={() => runCommand('guide.open')}
                className="flex-none rounded-badge focus-visible:focus-ring"
              >
                <Badge size="md" className="cursor-pointer hover:border-fg">
                  NO FLAT-FIELD
                </Badge>
              </button>
            ),
          },
          open.variant.recipe && {
            label: `RECIPE · ${open.variant.recipe.name}`,
            // Under every frame's steps (FR-ADJ-06): the readout shows only the frame's own.
            tip: `Recipe ${open.variant.recipe.name}: ${recipeSteps(open.variant.recipe, open.variant.meta.filmType, convention)}, under every frame’s own steps. Change it on the roll page.`,
            badge: (tip: string, label: string) => (
              <Badge data-part="recipe" tone="info" size="md" title={tip} className="max-w-50 min-w-0 overflow-hidden">
                <span className="truncate">{label}</span>
              </Badge>
            ),
          },
          scan.flat === 'missing' && {
            label: 'FLAT-FIELD MISSING',
            tip: 'The flat-field file is missing: frames render without it. Locate it on the roll page.',
            tone: 'bright' as const,
          },
          open.offline && {
            label: 'OFFLINE',
            tip: 'The scan’s drive isn’t connected: Locate… finds its folder',
          },
          open.variant.problem && {
            label: analysisProblem(open.variant.problem).label,
            tip: analysisProblem(open.variant.problem).text,
          },
          open.keptAt && {
            label: 'READ-ONLY FOLDER',
            tip: `The folder can’t be written to: this scan’s settings are kept in ${open.keptAt}`,
          },
          cpuFallback && {
            label: 'CPU PREVIEW',
            tip: 'The GPU self-test failed — previews render on the CPU and are slower. See Preferences.',
            tone: 'fallback' as const,
            component: 'CpuPreviewBadge',
          },
        ]}
      />
      <Readout
        label="View"
        keyName={keyLabel('view.toggleEdit', SCREEN_SCOPES[view])}
        part="view"
        title={commandTitle(detail ? 'review.open' : 'edit.open')}
        onClick={() => runCommand(detail ? 'review.open' : 'edit.open')}
      >
        {detail ? 'Edit' : 'Review'}
      </Readout>
      {!detail && (
        <Readout
          label="Layout"
          keyName={keyLabel('review.cycleLayout', SCREEN_SCOPES.scan)}
          part="layout"
          title={commandTitle('review.cycleLayout')}
          onClick={() => runCommand('review.cycleLayout')}
          className="w-24"
        >
          {REVIEW_MODES[reviewMode]}
        </Readout>
      )}
      <Readout
        label="Surround"
        keyName={keyLabel('view.cycleSurround', SCREEN_SCOPES[view])}
        part="surround"
        title={commandTitle('view.cycleSurround')}
        onClick={() => runCommand('view.cycleSurround')}
        className="w-23"
      >
        {SURROUNDS[surround].label}
      </Readout>
      <Readout label="Accepted" part="accepted" valueClassName="font-mono font-medium text-fg tabular-nums">
        {acceptedText(states)}
      </Readout>
      <Readout label="Skipped" part="skipped" valueClassName="font-mono font-medium text-fg tabular-nums">
        {stateCounts(states).skipped}
      </Readout>
      <div className="flex flex-none items-center border-l border-line pl-3">
        <button
          type="button"
          tabIndex={-1}
          title={commandTitle('shortcuts.toggle')}
          onClick={() => runCommand('shortcuts.toggle')}
          className="size-6 rounded-control border border-line-strong font-mono text-small text-fg-secondary hover:text-fg"
        >
          {keyLabel('shortcuts.toggle')}
        </button>
      </div>
    </div>
  );
}
