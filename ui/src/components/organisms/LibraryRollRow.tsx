import { memo } from 'react';
import type { RollEntry, ScanId, VariantId } from '../../backend/contract.gen';
import { fmt } from '../../domain/formats';
import { stripRowParts, stripThumb } from '../../domain/libraryLayout';
import type { FrameSummary, RowInfo } from '../../domain/rolls';
import { countAccepted } from '../../domain/states';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { Badge, Button, SelectionMarker } from '../atoms';
import { DayHeading } from '../molecules';
import { ThumbStrip } from './FilmStrip';

interface LibraryRollRowProps {
  roll: RollEntry;
  /** Its pick. */
  scan: ScanId | undefined;
  variant: VariantId | undefined;
  frames: FrameSummary[];
  offline: boolean;
  idx: number;
  selected: boolean;
  info: RowInfo;
  /** False while the list flings past: its thumbnails wait. */
  still?: boolean;
}

/** One roll in the strips view: its header line and a sideways-scrolling strip. */
export const LibraryRollRow = memo(function LibraryRollRow({
  roll,
  scan,
  variant,
  frames,
  offline,
  idx,
  selected,
  info,
  still = true,
}: LibraryRollRowProps) {
  const { setLibSel, openRoll, openScan, locate } = useApp.getState();
  const F = fmt(roll.format);
  const thumb = stripThumb(F);
  // The heights the library's layout gives it (domain/libraryLayout).
  const parts = stripRowParts({ format: F, dayHeading: !!info.dayHeading, grouped: info.grouped });
  const note = roll.notes.split('\n')[0];
  return (
    <>
      {info.dayHeading && <DayHeading height={parts.heading}>{info.dayHeading}</DayHeading>}
      <div
        data-roll-row={idx}
        data-component="LibraryRollRow"
        aria-current={selected || undefined}
        onClick={() => setLibSel(idx)}
        style={{ paddingTop: parts.gap, paddingBottom: parts.below }}
      >
        <div className="flex min-w-0 items-baseline gap-3 pr-6 pl-3" style={{ height: parts.header }}>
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
                size="xs"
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
            {countAccepted(frames.map((f) => f.state))}/{frames.length} accepted
          </span>
        </div>
        {/* It scrolls sideways by keys and the library's wheel, not as a scroller of its own (LibraryPage). */}
        <div
          data-strip={roll.id}
          className="overflow-hidden px-6"
          style={{ height: parts.lead + parts.strip, paddingTop: parts.lead }}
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
      </div>
    </>
  );
});
