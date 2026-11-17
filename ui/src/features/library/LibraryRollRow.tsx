import { memo, useCallback, useState } from 'react';
import { stripRowParts, stripThumb } from '../../domain/libraryLayout';
import type { LibraryRoll } from '../../domain/rolls';
import { acceptedText } from '../../domain/states';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { Badge, Button, SelectionMarker } from '../../ui';
import { ThumbStrip } from './Thumbs';

interface LibraryRollRowProps {
  row: LibraryRoll;
  idx: number;
  selected: boolean;
  /** Just under its month's heading: the layout gives it less room above. */
  headed?: boolean;
  /** False while the list flings past: its thumbnails wait. */
  still?: boolean;
}

/**
 * Whether a strip runs on past the view, before it and after it, and the ref
 * that watches the strip. It measures in the commit that draws the strip, so
 * a new row is whole before it's painted. Measured in an effect after it, a
 * row would leave an update for later at each redraw, and a fast scroll
 * keeps redrawing: React stops after 50 commits in a row that leave one.
 */
function useOutOfView() {
  const [out, setOut] = useState({ before: false, after: false });
  const watch = useCallback((strip: HTMLElement | null) => {
    if (!strip) return;
    const update = () => {
      const before = strip.scrollLeft > 0;
      const after = strip.scrollLeft + strip.clientWidth < strip.scrollWidth - 1;
      setOut((o) => (o.before === before && o.after === after ? o : { before, after }));
    };
    update();
    strip.addEventListener('scroll', update, { passive: true });
    const resized = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(update);
    resized?.observe(strip);
    return () => {
      strip.removeEventListener('scroll', update);
      resized?.disconnect();
    };
  }, []);
  return [out, watch] as const;
}

/** One roll in the strips view: its header line and a sideways-scrolling strip. */
export const LibraryRollRow = memo(function LibraryRollRow({
  row,
  idx,
  selected,
  headed = false,
  still = true,
}: LibraryRollRowProps) {
  const { setLibSel, openRoll, openScan, locate } = useApp.getState();
  const { roll, frames, offline, info, format: F } = row;
  // Its pick.
  const scan = row.scan?.id;
  const variant = row.variant?.id;
  const thumb = stripThumb(F);
  // The heights the library's layout gives it (domain/libraryLayout).
  const parts = stripRowParts({ format: F, tight: info.tight, headed });
  const note = roll.notes.split('\n')[0];
  const [out, watchStrip] = useOutOfView();
  return (
    <div
      data-roll-row={idx}
      data-component="LibraryRollRow"
      aria-current={selected || undefined}
      onClick={() => setLibSel(idx)}
      style={{ paddingTop: parts.gap, paddingBottom: parts.below }}
    >
      {/* The line's words on one baseline, in the middle of its height: the selection's background is even round them. */}
      <div
        className={cn('flex min-w-0 items-center pr-6 pl-3', selected && 'bg-row-selected')}
        style={{ height: parts.header }}
      >
        <div className="flex min-w-0 flex-1 items-baseline gap-3">
          <SelectionMarker on={selected} />
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              openRoll(roll.id);
            }}
            className={cn(
              'flex-none p-0 text-[14px] font-semibold whitespace-nowrap hover:underline',
              selected ? 'text-fg' : 'text-fg-soft',
            )}
          >
            {roll.name}
          </button>
          <span className="min-w-0 flex-[0_1_auto] truncate text-small text-fg-tertiary tabular-nums">{info.meta}</span>
          {roll.notes.trim() && (
            <span data-component="NoteLine" className="max-w-[360px] min-w-0 truncate text-small text-fg-muted italic">
              {note}
            </span>
          )}
          {offline && (
            <span className="flex items-center gap-2">
              <Badge>OFFLINE</Badge>
              <span className="text-small text-fg-tertiary">drive not connected · cached thumbnails</span>
              <Button
                size="22"
                onClick={(e) => {
                  e.stopPropagation();
                  void locate(roll.id);
                }}
              >
                Locate…
              </Button>
            </span>
          )}
          <div className="flex-1" />
          <span className="font-mono text-small whitespace-nowrap text-fg-secondary tabular-nums">
            {acceptedText(frames.map((f) => f.state))}
          </span>
        </div>
      </div>
      <div className="relative" style={{ height: parts.lead + parts.strip }}>
        {/* It scrolls sideways by keys and the library's wheel, not as a scroller of its own (LibraryPage). */}
        <div
          ref={watchStrip}
          data-strip={roll.id}
          className="h-full overflow-hidden px-6"
          style={{ paddingTop: parts.lead }}
        >
          {scan && variant && (
            <ThumbStrip
              scan={scan}
              variant={variant}
              frames={frames}
              format={F}
              width={thumb.width}
              height={thumb.height}
              gap={thumb.gap}
              still={still}
              className="align-top"
              onFrameClick={(i) => void openScan(roll.id, i)}
            />
          )}
        </div>
        {/* It runs on: the strip fades out at that edge. */}
        {out.before && (
          <div
            aria-hidden
            data-part="before"
            className="pointer-events-none absolute inset-y-0 left-0 w-10 bg-linear-to-r from-app"
          />
        )}
        {out.after && (
          <div
            aria-hidden
            data-part="after"
            className="pointer-events-none absolute inset-y-0 right-0 w-16 bg-linear-to-l from-app"
          />
        )}
      </div>
    </div>
  );
});
