import { memo, useLayoutEffect, useRef } from 'react';
import type { FrameId } from '../../backend/contract.gen';
import { FILMSTRIP_THUMB, filmstripHeight } from '../../domain/filmstrip';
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

/** Edit's filmstrip (FR-LAB-01): the roll as one length of film under the picture, the active frame in the middle. */
export function EditFilmstrip() {
  const on = useData((d) => preferences(d).editFilmstrip);
  const open = useOpen();
  const roll = useCurRoll();
  const { index } = useActive();
  const variant = open?.variant.meta.id;
  const winH = useWindowSize().h;
  const F = roll && fmt(roll.format);
  const height = F ? filmstripHeight(winH, F.sp) : 0;
  const shown = on && height > 0;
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
  }, [index, shown, variant]);
  if (!shown || !open || !F) return null;
  const w = Math.round(FILMSTRIP_THUMB * F.ar);
  const ids = open.frameIds;
  return (
    <div
      ref={ref}
      data-component="EditFilmstrip"
      // A mouse's wheel moves it along, as a trackpad does.
      onWheel={(e) => {
        if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) e.currentTarget.scrollLeft += e.deltaY;
      }}
      className="flex flex-none [scrollbar-width:none] items-center overflow-x-auto overflow-y-hidden border-t border-line-subtle bg-app"
      style={{ height }}
    >
      {/* Centred while it's shorter than the window: a 120 roll is twelve frames. */}
      <FilmStrip
        className="mx-auto flex-none"
        keys={ids}
        width={w}
        gap={4}
        sprockets={F.sp}
        frame={(i) => (
          <Tile id={ids[i]} index={i} active={i === index} before={null} width={w} height={FILMSTRIP_THUMB} inEdit />
        )}
        label={(i) => <Edge id={ids[i]} width={w} active={i === index} />}
      />
    </div>
  );
}
