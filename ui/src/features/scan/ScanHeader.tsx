import { commandTitle, runCommand } from '../../commands';
import { analysisProblem } from '../../domain/problems';
import { recipeSteps } from '../../domain/recipes';
import { progressText } from '../../domain/states';
import { PROCESS_LABELS } from '../../domain/stocks';
import { REVIEW_MODE_KEYS, REVIEW_MODES, SURROUND_KEYS, SURROUNDS } from '../../domain/types';
import { keyLabel } from '../../keys/describe';
import { surroundOf, useApp } from '../../store/app';
import { preferences, useData } from '../../store/data';
import { useCurRoll, useOpen, useOpenStates, useScans } from '../../store/hooks';
import { Badge, Pipe, Segmented } from '../../ui';
import { cn } from '../../lib/cn';
import { useInnerSize } from '../../lib/size';
import { Fragment, useLayoutEffect, useRef, useState, type ReactNode } from 'react';

const VIEW = [
  { value: 'scan', label: 'Review' },
  { value: 'detail', label: 'Edit' },
] as const;
const LAYOUT = REVIEW_MODE_KEYS.map((value) => ({ value, label: REVIEW_MODES[value] }));
const SURROUND = SURROUND_KEYS.map((value) => ({ value, label: SURROUNDS[value].label }));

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

/** The roll's name, the scan's details and its notes. The details shorten first; with no room for the notes, one "N NOTES" badge says them in its tip, and only then does the name shorten (§10). */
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
  const folded = useRef<HTMLSpanElement>(null);
  // Read again whenever the room the details leave changes, which their own length doesn't.
  const { width } = useInnerSize(zone);
  // The notes' width whole, once per set of them: folded, they aren't there to measure.
  const [whole, setWhole] = useState<{ key: string; width: number } | null>(null);
  const [fold, setFold] = useState(false);
  useLayoutEffect(() => {
    if (!zone) return;
    const gap = parseFloat(getComputedStyle(zone).columnGap);
    const need = row.current ? row.current.offsetWidth + gap : whole?.key === key ? whole.width : null;
    if (need === null) return setFold(false);
    if (row.current && whole?.key !== key) setWhole({ key, width: need });
    setFold(need > zone.clientWidth + (folded.current ? folded.current.offsetWidth + gap : 0));
  }, [zone, width, key, whole, fold]);
  return (
    <>
      <span title={name} className={cn('font-semibold text-fg', fold ? 'min-w-0 truncate' : 'flex-none')}>
        {name}
      </span>
      <div ref={setZone} className="flex min-w-0 flex-[1_1_0] items-center gap-2.5 overflow-hidden">
        <span className="min-w-0 flex-[0_1_auto] truncate">{details}</span>
        {!fold && shown.length > 0 && (
          <div ref={row} className="flex w-max flex-none items-center gap-2.5">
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
      </div>
      {fold && (
        <Badge ref={folded} size="md" data-part="notes" title={shown.map((n) => `${n.label}: ${n.tip}`).join('\n')}>
          {shown.length} {shown.length > 1 ? 'NOTES' : 'NOTE'}
        </Badge>
      )}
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
  return (
    <div
      data-component="ScanHeader"
      className="flex h-header flex-none items-center gap-2.5 overflow-hidden border-b border-line-subtle pr-4 pl-2 text-control whitespace-nowrap text-fg-secondary"
    >
      <button
        type="button"
        title={`Back (${keyLabel('nav.up')})`}
        onClick={() => runCommand('nav.up')}
        className="size-7 flex-none text-heading font-normal text-fg-secondary hover:text-fg"
      >
        ‹
      </button>
      <ScanTitle
        name={roll.name}
        details={
          <>
            <Pipe /> {roll.stock?.name ?? 'No stock'} <Pipe /> {scan.name} · {open.variant.meta.name} <Pipe />{' '}
            <span className="font-mono text-meta">{PROCESS_LABELS[open.variant.meta.filmType]}</span> <Pipe />{' '}
            <span title={LEVELS[open.variant.levels.mode].tip}>Levels: {LEVELS[open.variant.levels.mode].label}</span>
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
      <Segmented
        size="xs"
        options={VIEW}
        value={detail ? 'detail' : 'scan'}
        onChange={(v) => runCommand(v === 'detail' ? 'edit.open' : 'review.open')}
        aria-label="Review or edit"
      />
      {!detail && (
        <Segmented
          size="xs"
          options={LAYOUT}
          value={reviewMode}
          onChange={(layout) => runCommand('review.setLayout', { layout })}
          aria-label="Review layout"
        />
      )}
      <Pipe />
      {/* A label, so the first to go when the window is narrow (§10). */}
      <span className="text-meta text-fg-tertiary max-lg:hidden">Surround</span>
      <Segmented
        size="xs"
        options={SURROUND}
        value={surround}
        onChange={(value) => runCommand('view.setSurround', { which: detail ? 'edit' : 'review', value })}
        optionClassName="px-2"
        aria-label="Surround"
      />
      <Pipe />
      <span className="flex-none font-mono text-control font-medium text-fg tabular-nums">{progressText(states)}</span>
      <button
        type="button"
        title={commandTitle('shortcuts.toggle')}
        onClick={() => runCommand('shortcuts.toggle')}
        className="size-6 flex-none rounded-control border border-line-strong font-mono text-small text-fg-secondary hover:text-fg"
      >
        {keyLabel('shortcuts.toggle')}
      </button>
    </div>
  );
}
