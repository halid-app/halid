import { memo, useLayoutEffect, useRef } from 'react';
import type { FrameId } from '../../backend/contract.gen';
import { filmstripHeight, filmstripThumb } from '../../domain/filmstrip';
import { fmt } from '../../domain/formats';
import { useWindowSize } from '../../hooks/useWindowSize';
import { preferences, useData } from '../../store/data';
import { useActive, useCurRoll, useFrame, useOpen } from '../../store/hooks';
import { EdgeLabel, FilmStrip } from '../../ui';
import { Tile } from './ReviewStrip';

/** Under a thumbnail too narrow for both, the frame's number alone. */
const NARROW = 64;

const Edge = memo(function Edge({ id, width, active }: { id: FrameId; width: number; active: boolean }) {
  const frame = useFrame(id);
  if (!frame) return null;
  return (
    <EdgeLabel
      n={frame.index}
      width={width}
      active={active}
      right={width < NARROW ? '' : undefined}
      skipped={frame.edit.state === 'skipped'}
    />
  );
});

/** Edit's filmstrip (FR-LAB-01): the roll as film under the picture, cut as its strips are, the active frame in the middle. */
export function EditFilmstrip() {
  const shown = useData((d) => preferences(d).editFilmstrip);
  const open = useOpen();
  const roll = useCurRoll();
  const { index } = useActive();
  const variant = open?.variant.meta.id;
  const winH = useWindowSize().h;
  const ref = useRef<HTMLDivElement>(null);
  const placed = useRef(false);
  useLayoutEffect(() => {
    const tile = ref.current?.querySelectorAll('[data-component="StripFrame"]')[index];
    if (!tile) {
      placed.current = false;
      return;
    }
    // Where it opens, at once; from there it glides along with the frame.
    tile.scrollIntoView({ inline: 'center', block: 'nearest', behavior: placed.current ? 'smooth' : 'instant' });
    placed.current = true;
  }, [index, shown, winH, variant]);
  if (!shown || !open || !roll) return null;
  const F = fmt(roll.format);
  const h = filmstripThumb(winH);
  const w = Math.round(h * F.ar);
  const per = open.framesPerStrip;
  const strips = Array.from({ length: Math.ceil(open.frameIds.length / per) }, (_, s) =>
    open.frameIds.slice(s * per, s * per + per),
  );
  return (
    <div
      ref={ref}
      data-component="EditFilmstrip"
      // A mouse's wheel moves it along, as a trackpad does.
      onWheel={(e) => {
        if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) e.currentTarget.scrollLeft += e.deltaY;
      }}
      className="flex flex-none [scrollbar-width:none] items-center gap-2 overflow-x-auto overflow-y-hidden border-t border-line-subtle bg-app px-4"
      style={{ height: filmstripHeight(winH, F.sp) }}
    >
      {strips.map((ids, s) => (
        <FilmStrip
          key={ids[0]}
          className="flex-none"
          keys={ids}
          width={w}
          gap={4}
          sprockets={F.sp}
          frame={(j) => (
            <Tile
              id={ids[j]}
              index={s * per + j}
              active={s * per + j === index}
              before={null}
              width={w}
              height={h}
              inEdit
            />
          )}
          label={(j) => <Edge id={ids[j]} width={w} active={s * per + j === index} />}
        />
      ))}
    </div>
  );
}
