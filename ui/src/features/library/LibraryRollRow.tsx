import { memo, useEffect, useState } from 'react';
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
  /** False while the list flings past: its thumbnails wait. */
  still?: boolean;
}

/** The room a strip keeps at either end (its `px-6`). */
const STRIP_PAD = 24;

/** How much of a strip is out of view: something before it, and how many frames after it. */
function useOutOfView(strip: HTMLElement | null, frames: number, step: number) {
  const [out, setOut] = useState({ before: false, after: 0 });
  useEffect(() => {
    if (!strip) return;
    const update = () => {
      // Not laid out (jsdom): nothing to say.
      const seen = strip.clientWidth ? Math.ceil((strip.scrollLeft + strip.clientWidth - STRIP_PAD) / step) : frames;
      const before = strip.scrollLeft > 0;
      const after = Math.max(0, frames - seen);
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
  }, [strip, frames, step]);
  return out;
}

/** One roll in the strips view: its header line and a sideways-scrolling strip. */
export const LibraryRollRow = memo(function LibraryRollRow({ row, idx, selected, still = true }: LibraryRollRowProps) {
  const { setLibSel, openRoll, openScan, locate } = useApp.getState();
  const { roll, frames, offline, info, format: F } = row;
  // Its pick.
  const scan = row.scan?.id;
  const variant = row.variant?.id;
  const thumb = stripThumb(F);
  // The heights the library's layout gives it (domain/libraryLayout).
  const parts = stripRowParts({ format: F, tight: info.tight });
  const note = roll.notes.split('\n')[0];
  const [strip, setStrip] = useState<HTMLDivElement | null>(null);
  const out = useOutOfView(strip, frames.length, thumb.width + thumb.gap);
  return (
    <div
      data-roll-row={idx}
      data-component="LibraryRollRow"
      aria-current={selected || undefined}
      onClick={() => setLibSel(idx)}
      style={{ paddingTop: parts.gap, paddingBottom: parts.below }}
    >
      <div
        className={cn('flex min-w-0 items-baseline gap-3 pr-6 pl-3', selected && 'bg-row-selected')}
        style={{ height: parts.header }}
      >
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
      <div className="relative" style={{ height: parts.lead + parts.strip }}>
        {/* It scrolls sideways by keys and the library's wheel, not as a scroller of its own (LibraryPage). */}
        <div
          ref={setStrip}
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
        {out.before && (
          <div aria-hidden className="pointer-events-none absolute inset-y-0 left-0 w-10 bg-linear-to-r from-app" />
        )}
        {out.after > 0 && (
          <button
            type="button"
            data-part="more"
            title={`${out.after} more frame${out.after === 1 ? '' : 's'}`}
            onClick={(e) => {
              e.stopPropagation();
              strip?.scrollBy({ left: strip.clientWidth * 0.8, behavior: 'smooth' });
            }}
            className="absolute inset-y-0 right-0 flex w-20 items-center justify-end bg-linear-to-l from-app from-35% pr-3 font-mono text-small text-fg-secondary hover:text-fg"
          >
            +{out.after}
          </button>
        )}
      </div>
    </div>
  );
});
