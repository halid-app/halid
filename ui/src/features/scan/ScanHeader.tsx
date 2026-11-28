import { commandTitle, runCommand } from '../../commands';
import { analysisProblem } from '../../domain/problems';
import { recipeSteps } from '../../domain/recipes';
import { acceptedText } from '../../domain/states';
import { PROCESS_LABELS } from '../../domain/stocks';
import { REVIEW_MODE_KEYS, REVIEW_MODES, SURROUND_KEYS, SURROUNDS } from '../../domain/types';
import { keyLabel } from '../../keys/describe';
import { surroundOf, useApp } from '../../store/app';
import { preferences, useData } from '../../store/data';
import { useCurRoll, useOpen, useOpenStates, useScans } from '../../store/hooks';
import { Badge, Pipe, Segmented } from '../../ui';

const VIEW = [
  { value: 'scan', label: 'Review' },
  { value: 'detail', label: 'Edit' },
] as const;
const LAYOUT = REVIEW_MODE_KEYS.map((value) => ({ value, label: REVIEW_MODES[value] }));
const SURROUND = SURROUND_KEYS.map((value) => ({ value, label: SURROUNDS[value].label }));

const LEVELS = { roll: 'Roll', frame: 'Frame' } as const;

/** Review/Edit header (44px). The detail text is the first to shorten. */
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
        // eslint-disable-next-line no-restricted-syntax -- the back arrow's glyph, at the heading's size but not its weight
        className="size-7 text-[15px] text-fg-secondary hover:text-fg"
      >
        ‹
      </button>
      <span className="flex-none font-semibold text-fg">{roll.name}</span>
      <span className="min-w-0 flex-[0_1_auto] truncate">
        <Pipe /> {roll.stock?.name ?? 'No stock'} <Pipe /> {scan.name} · {open.variant.meta.name} <Pipe />{' '}
        <span className="font-mono text-meta">{PROCESS_LABELS[open.variant.meta.filmType]}</span> <Pipe /> Levels:{' '}
        {LEVELS[open.variant.levels.mode]}
      </span>
      {scan.flat === 'none' && (
        // What it means, and how to shoot one: the guide (FR-IMP-06).
        <button
          type="button"
          data-part="no-flat"
          title="This scan has no flat-field: the guide says why it helps, and how to shoot one"
          onClick={() => runCommand('guide.open')}
          className="flex-none rounded-badge focus-visible:focus-ring"
        >
          <Badge size="md" className="cursor-pointer hover:border-fg">
            NO FLAT-FIELD
          </Badge>
        </button>
      )}
      {open.variant.recipe && (
        // Under every frame's steps (FR-ADJ-06): the readout shows only the frame's own.
        <Badge
          data-part="recipe"
          tone="info"
          size="md"
          title={`Recipe ${open.variant.recipe.name}: ${recipeSteps(open.variant.recipe, open.variant.meta.filmType, convention)}, under every frame’s own steps. Change it on the roll page.`}
          className="max-w-50 min-w-0 overflow-hidden"
        >
          <span className="truncate">RECIPE · {open.variant.recipe.name}</span>
        </Badge>
      )}
      {scan.flat === 'missing' && (
        <Badge
          tone="bright"
          size="md"
          title="The flat-field file is missing: frames render without it. Locate it on the roll page."
        >
          FLAT-FIELD MISSING
        </Badge>
      )}
      {open.offline && <Badge size="md">OFFLINE</Badge>}
      {open.variant.problem && (
        <Badge size="md" title={analysisProblem(open.variant.problem).text}>
          {analysisProblem(open.variant.problem).label}
        </Badge>
      )}
      {open.keptAt && (
        <Badge size="md" title={`The folder can’t be written to: this scan’s settings are kept in ${open.keptAt}`}>
          READ-ONLY FOLDER
        </Badge>
      )}
      {cpuFallback && (
        <Badge
          data-component="CpuPreviewBadge"
          tone="fallback"
          size="md"
          title="The GPU self-test failed — previews render on the CPU and are slower. See Preferences."
        >
          CPU PREVIEW
        </Badge>
      )}
      <div className="flex-1" />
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
      <span className="text-meta text-fg-muted">Surround</span>
      <Segmented
        size="xs"
        options={SURROUND}
        value={surround}
        onChange={(value) => runCommand('view.setSurround', { which: detail ? 'edit' : 'review', value })}
        optionClassName="px-2"
        aria-label="Surround"
      />
      <Pipe />
      <span className="font-mono text-control font-medium text-fg tabular-nums">{acceptedText(states)}</span>
      <button
        type="button"
        title={commandTitle('shortcuts.toggle')}
        onClick={() => runCommand('shortcuts.toggle')}
        className="size-6 rounded-control border border-line-strong font-mono text-small text-fg-secondary hover:text-fg"
      >
        {keyLabel('shortcuts.toggle')}
      </button>
    </div>
  );
}
