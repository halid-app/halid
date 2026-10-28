// A strip of the open scan in Review. Every tile, edge label and caption
// subscribes to its own frame and is memoised, so a keypress re-renders only
// the frame it changed (SPEC §9.1, NFR-PERF-01). Each frame has a place of
// its format's shape on the strip, and shows whole in it.
import { memo, useMemo } from 'react';
import type { BeforeShows, FilmType, FrameId } from '../../backend/contract.gen';
import { backend } from '../../backend';
import { shown } from '../../backend/latency';
import { correctionsText } from '../../domain/steps';
import { useShallow } from 'zustand/react/shallow';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { useBefore, useFrame } from '../../store/hooks';
import { selectedRange } from '../../store/selection';
import { EdgeLabel, StripFrame } from '../molecules';
import { FilmStrip } from './FilmStrip';
import { FrameRail } from './FrameRail';

/** A frame clicked; with Shift, the selection extended to it (FR-ROLL-03). */
const pickFrame = (i: number, extend: boolean) => (extend ? useApp.getState().selectTo(i) : useApp.getState().go(i));

/** A frame double-clicked: Edit, on it. */
function editFrame(i: number) {
  useApp.getState().go(i);
  useApp.getState().setScreen('detail');
}

interface TileProps {
  id: FrameId;
  index: number;
  active: boolean;
  /** Its before: `\` held on the active frame. */
  before: BeforeShows | null;
  width: number;
  height: number;
  big: boolean;
}

const Tile = memo(function Tile({ id, index, active, before, width, height, big }: TileProps) {
  const frame = useFrame(id);
  const scan = useData((d) => d.open?.scan.id);
  const variant = useData((d) => d.open?.variant.meta.id);
  const n = frame?.index ?? index + 1;
  const rev = frame?.rev ?? 0;
  // Not rendered yet: the embedded preview stands in (FR-IMP-03).
  const rendered = !!frame?.stats;
  const output = frame?.layout?.outputSize;
  const picture = useMemo(() => {
    if (!scan || !variant) return { src: '' };
    const ref = { scan, variant, frame: id, index: n };
    const p = backend().previews.frame(ref, rev, big ? 'detail' : 'tile', before);
    return rendered ? p : { ...p, placeholder: backend().previews.embedded(ref).src };
  }, [scan, variant, id, n, rev, big, before, rendered]);
  return (
    <StripFrame
      picture={picture}
      output={output && { w: output[0], h: output[1] }}
      dim={frame?.edit.state === 'skipped'}
      width={width}
      height={height}
      active={active}
      title="Double-click or Z to edit"
      onClick={(e) => {
        e.stopPropagation();
        pickFrame(index, e.shiftKey);
      }}
      onDoubleClick={() => editFrame(index)}
      onShown={() => shown(id, 'tile')}
    />
  );
});

/** The edge print under a tile; in Overview it carries the frame's corrections. */
const Label = memo(function Label({
  id,
  width,
  active,
  selected,
  film,
  corrections,
}: {
  id: FrameId;
  width: number;
  active: boolean;
  selected: boolean;
  film: FilmType;
  corrections: boolean;
}) {
  const frame = useFrame(id);
  if (!frame) return null;
  return (
    <EdgeLabel
      n={frame.index}
      width={width}
      active={active}
      selected={selected}
      review
      middle={corrections ? correctionsText(film, frame.steps) : undefined}
    />
  );
});

interface ReviewStripProps {
  ids: readonly FrameId[];
  /** The position of the first in the scan, from 0. */
  first: number;
  width: number;
  height: number;
  gap: number;
  sprockets: boolean;
  big?: boolean;
  /** `grid` (Overview) prints the corrections on the edge; `focus` (Strip, Single) in the caption. */
  layout: 'grid' | 'focus';
}

/**
 * The frames `ids` of the open scan, from `first`: the active one, its
 * before while `\` is held, and the frames selected (FR-ROLL-03), as the
 * store has them. A click picks a frame, a double-click edits it.
 */
export function ReviewStrip({ ids, first, width, height, gap, sprockets, big = false, layout }: ReviewStripProps) {
  const active = useApp((s) => s.active);
  const before = useBefore();
  const selected = useApp(useShallow((s) => (s.selection ? selectedRange(s) : null)));
  const film = useData((d) => d.open?.variant.meta.filmType);
  if (!film) return null;
  const isSelected = (i: number) => !!selected && i >= selected[0] && i <= selected[1];
  return (
    <FilmStrip
      keys={ids}
      width={width}
      gap={gap}
      sprockets={sprockets}
      variant="review"
      frame={(j) => (
        <Tile
          id={ids[j]}
          index={first + j}
          active={first + j === active}
          before={first + j === active ? before : null}
          width={width}
          height={height}
          big={big}
        />
      )}
      label={(j) => (
        <Label
          id={ids[j]}
          width={width}
          active={first + j === active}
          selected={isSelected(first + j)}
          film={film}
          corrections={layout === 'grid'}
        />
      )}
    >
      <FrameRail
        ids={ids}
        first={first}
        active={active}
        film={film}
        width={width}
        gap={gap}
        layout={layout}
        onFrameClick={pickFrame}
      />
    </FilmStrip>
  );
}
