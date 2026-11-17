// A strip of the open scan in Review. Every tile, edge label and caption
// subscribes to its own frame and is memoised, so a keypress re-renders only
// the frame it changed (SPEC §9.1, NFR-PERF-01). Each frame has a place of
// its format's shape on the strip, and shows whole in it.
import { memo, useMemo } from 'react';
import type { BeforeShows, FilmType, FrameId } from '../../backend/contract.gen';
import { backend } from '../../backend';
import { shown } from '../../backend/latency';
import { boxPixels, pictureBox } from '../../domain/shape';
import { correctionsText } from '../../domain/steps';
import { useShallow } from 'zustand/react/shallow';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { useBefore, useFrame } from '../../store/hooks';
import { selectedRange } from '../../store/selection';
import { EdgeLabel, StripFrame, FilmStrip } from '../../ui';
import { FrameRail } from './FrameRail';

/** A frame clicked; with Shift, the selection extended to it (FR-ROLL-03). */
const pickFrame = (i: number, extend: boolean) => (extend ? useApp.getState().selectTo(i) : useApp.getState().go(i));

/**
 * The device pixels a frame's picture covers in its place (`width` × `height` CSS pixels), once its shape is
 * known: what it's asked for at (SPEC §9.4).
 */
const ownSize = (output: readonly number[] | undefined, width: number, height: number) =>
  output
    ? boxPixels(pictureBox({ w: output[0], h: output[1] }, { w: width, h: height }, window.devicePixelRatio || 1))
    : null;

/**
 * Frames of the open scan, at their own size in places of `width` × `height`, fetched ahead: the next strip,
 * whose tiles are rendered ahead, is then sharp from the moment it shows. The engine keeps them.
 */
export function fetchAhead(ids: readonly FrameId[], width: number, height: number) {
  const d = useData.getState();
  const [scan, variant] = [d.open?.scan.id, d.open?.variant.meta.id];
  if (!scan || !variant) return;
  for (const id of ids) {
    const frame = d.frames[id];
    const px = frame?.stats ? ownSize(frame.layout?.outputSize, width, height) : null;
    if (!frame || !px) continue;
    const { src } = backend().previews.frame({ scan, variant, frame: id, index: frame.index }, frame.rev, px, null);
    if (src) new Image().src = src;
  }
}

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
}

const Tile = memo(function Tile({ id, index, active, before, width, height }: TileProps) {
  const frame = useFrame(id);
  const scan = useData((d) => d.open?.scan.id);
  const variant = useData((d) => d.open?.variant.meta.id);
  const n = frame?.index ?? index + 1;
  const rev = frame?.rev ?? 0;
  // Not rendered yet: the embedded preview stands in (FR-IMP-03).
  const rendered = !!frame?.stats;
  const output = frame?.layout?.outputSize;
  // Once its shape is known, the frame at the device pixels its picture
  // covers, over its tile until it comes (SPEC §9.4).
  const px = ownSize(output, width, height);
  const [pw, ph] = [px?.w ?? 0, px?.h ?? 0];
  const picture = useMemo(() => {
    if (!scan || !variant) return { src: '' };
    const ref = { scan, variant, frame: id, index: n };
    const previews = backend().previews;
    const tile = previews.frame(ref, rev, 'tile', before);
    if (!rendered) return { ...tile, placeholder: previews.embedded(ref).src };
    return pw && ph ? { ...previews.frame(ref, rev, { w: pw, h: ph }, before), placeholder: tile.src } : tile;
  }, [scan, variant, id, n, rev, before, rendered, pw, ph]);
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
      latestRender={frame?.stats}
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
  /** `grid` (Overview) prints the corrections on the edge; `focus` (Strip, Single) in the caption. */
  layout: 'grid' | 'focus';
}

/**
 * The frames `ids` of the open scan, from `first`: the active one, its
 * before while `\` is held, and the frames selected (FR-ROLL-03), as the
 * store has them. A click picks a frame, a double-click edits it.
 */
export function ReviewStrip({ ids, first, width, height, gap, sprockets, layout }: ReviewStripProps) {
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
