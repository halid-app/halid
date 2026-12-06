// Each tile, label and caption subscribes to its own frame, so a keypress re-renders only that one (NFR-PERF-01).
import { memo, useMemo } from 'react';
import type { BeforeShows, FilmType, FrameId } from '../../backend/contract.gen';
import { backend } from '../../backend';
import { runCommand } from '../../commands';
import { shown } from '../../backend/latency';
import { boxPixels, likeOutput, pictureBox } from '../../domain/shape';
import { correctionsText } from '../../domain/steps';
import { keyLabel } from '../../keys/describe';
import { useKeymap } from '../../keys/keymap';
import { useShallow } from 'zustand/react/shallow';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { useBefore, useFrame } from '../../store/hooks';
import { selectedRange } from '../../store/selection';
import { EdgeLabel, StripFrame, FilmStrip } from '../../ui';
import { FrameRail } from './FrameRail';

/** A frame clicked; with Shift, the selection extended to it (FR-ROLL-03). */
const pickFrame = (i: number, extend: boolean) => (extend ? useApp.getState().selectTo(i) : useApp.getState().go(i));

/** The device pixels a frame's picture covers in its place, once its shape is known (SPEC §9.4). */
const ownSize = (output: readonly number[] | undefined, width: number, height: number) =>
  output
    ? boxPixels(pictureBox({ w: output[0], h: output[1] }, { w: width, h: height }, window.devicePixelRatio || 1))
    : null;

/** Fetched ahead, the next strip is sharp from the moment it shows; the engine keeps them. */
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

function editFrame(i: number) {
  useApp.getState().go(i);
  runCommand('edit.open');
}

interface TileProps {
  id: FrameId;
  index: number;
  active: boolean;
  /** Its before: `\` held on the active frame. */
  before: BeforeShows | null;
  width: number;
  height: number;
  /** Edit's filmstrip: a click only goes to it, and it stays at the tile's size, so a correction renders the picture, not its thumbnail again. */
  inEdit?: boolean;
}

export const Tile = memo(function Tile({ id, index, active, before, width, height, inEdit = false }: TileProps) {
  useKeymap();
  const frame = useFrame(id);
  const scan = useData((d) => d.open?.scan.id);
  const variant = useData((d) => d.open?.variant.meta.id);
  const mirrored = useData((d) => !!d.open?.scan.setup?.mirrored);
  const upsideDown = useData((d) => !!d.open?.scan.upsideDown);
  const n = frame?.index ?? index + 1;
  const rev = frame?.rev ?? 0;
  // Not rendered yet: the embedded preview stands in (FR-IMP-03).
  const rendered = !!frame?.stats;
  const output = frame?.layout?.outputSize;
  // Once its shape is known, the frame at its own size, over its tile until it comes (SPEC §9.4).
  const px = inEdit ? null : ownSize(output, width, height);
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
      width={width}
      height={height}
      active={active}
      title={inEdit ? undefined : `Double-click or ${keyLabel('view.toggleEdit', ['scan'])} to edit`}
      onClick={(e) => {
        e.stopPropagation();
        pickFrame(index, e.shiftKey);
      }}
      onDoubleClick={inEdit ? undefined : () => editFrame(index)}
      onShown={() => shown(id, 'tile')}
      latestRender={frame?.stats}
      // The camera's preview, standing in, as the scan turns its captures; a render has its own turns.
      placeholderClassName={rendered ? undefined : likeOutput({ mirrored, upsideDown })}
    />
  );
});

/** The edge print under a tile; in Overview and Single it carries the frame's corrections. */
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
      skipped={frame.edit.state === 'skipped'}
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
  /** `grid` (Overview) and `single` print the corrections on the edge, `focus` (Strip) in the caption; Single has no caption, as the bar says the one frame's state and EV. */
  layout: 'grid' | 'focus' | 'single';
}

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
          corrections={layout !== 'focus'}
        />
      )}
    >
      {layout !== 'single' && (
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
      )}
    </FilmStrip>
  );
}
