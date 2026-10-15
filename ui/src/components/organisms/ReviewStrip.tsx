// A strip of the open scan in Review. Every tile, edge label and caption
// subscribes to its own frame and is memoised, so a keypress re-renders only
// the frame it changed (SPEC §9.1, NFR-PERF-01). Each frame has a place of
// its format's shape on the strip, and shows whole in it.
import { memo, useMemo, useState } from 'react';
import type { BeforeShows, FilmType, FrameId } from '../../backend/contract.gen';
import { backend } from '../../backend';
import { shown } from '../../backend/latency';
import { placed, shownOutput } from '../../domain/shape';
import { correctionsText } from '../../domain/steps';
import { useData } from '../../store/data';
import { useFrame } from '../../store/hooks';
import { Frame } from '../atoms';
import { EdgeLabel } from '../molecules';
import { FilmStrip } from './FilmStrip';
import { FrameRail } from './FrameRail';

interface TileProps {
  id: FrameId;
  index: number;
  active: boolean;
  /** Its before: `\` held on the active frame. */
  before: BeforeShows | null;
  width: number;
  height: number;
  big: boolean;
  onClick: (i: number) => void;
  onDoubleClick: (i: number) => void;
}

const Tile = memo(function Tile({ id, index, active, before, width, height, big, onClick, onDoubleClick }: TileProps) {
  const frame = useFrame(id);
  const scan = useData((d) => d.open?.scan.id);
  const variant = useData((d) => d.open?.variant.meta.id);
  const n = frame?.index ?? index + 1;
  const rev = frame?.rev ?? 0;
  // Not rendered yet: the embedded preview stands in (FR-IMP-03).
  const rendered = !!frame?.stats;
  // The picture on show, in pixels, once it has loaded: its shape.
  const [drawn, setDrawn] = useState<[number, number] | null>(null);
  const place = { w: width, h: height };
  const output = frame?.layout?.outputSize;
  const size = placed(shownOutput(output ? { w: output[0], h: output[1] } : place, drawn), place);
  const picture = useMemo(() => {
    if (!scan || !variant) return { src: '' };
    const ref = { scan, variant, frame: id, index: n };
    const p = backend().previews.frame(ref, rev, big ? 'detail' : 'tile', before);
    return rendered ? p : { ...p, placeholder: backend().previews.embedded(ref).src };
  }, [scan, variant, id, n, rev, big, before, rendered]);
  return (
    <div
      data-component="ReviewTile"
      title="Double-click or Z to edit"
      onClick={(e) => {
        e.stopPropagation();
        onClick(index);
      }}
      onDoubleClick={() => onDoubleClick(index)}
      className="flex flex-none cursor-pointer items-center justify-center"
      style={{ width, height }}
    >
      <Frame
        picture={picture}
        dim={frame?.edit.state === 'skipped'}
        width={size.w}
        height={size.h}
        active={active}
        onShown={(img) => {
          shown(id, 'tile');
          setDrawn([img.naturalWidth, img.naturalHeight]);
        }}
      />
    </div>
  );
});

/** The edge print under a tile; in Overview it carries the frame's corrections. */
const Label = memo(function Label({
  id,
  width,
  active,
  film,
  corrections,
}: {
  id: FrameId;
  width: number;
  active: boolean;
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
      review
      middle={corrections ? correctionsText(film, frame.steps) : undefined}
    />
  );
});

interface ReviewStripProps {
  ids: readonly FrameId[];
  /** The position of the first in the scan, from 0. */
  first: number;
  active: number;
  /** The active frame's before, while `\` is held. */
  before: BeforeShows | null;
  film: FilmType;
  width: number;
  height: number;
  gap: number;
  sprockets: boolean;
  big?: boolean;
  /** `grid` (Overview) prints the corrections on the edge; `focus` (Strip, Single) in the caption. */
  layout: 'grid' | 'focus';
  onFrameClick: (i: number) => void;
  onFrameDoubleClick: (i: number) => void;
}

export function ReviewStrip({
  ids,
  first,
  active,
  before,
  film,
  width,
  height,
  gap,
  sprockets,
  big = false,
  layout,
  onFrameClick,
  onFrameDoubleClick,
}: ReviewStripProps) {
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
          onClick={onFrameClick}
          onDoubleClick={onFrameDoubleClick}
        />
      )}
      label={(j) => (
        <Label id={ids[j]} width={width} active={first + j === active} film={film} corrections={layout === 'grid'} />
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
        onFrameClick={onFrameClick}
      />
    </FilmStrip>
  );
}
