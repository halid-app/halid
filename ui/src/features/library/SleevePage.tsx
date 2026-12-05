import { memo } from 'react';
import { shotText, showDay } from '../../domain/dates';
import { sleeveRows, SLEEVES } from '../../domain/libraryLayout';
import type { LibraryRoll } from '../../domain/rolls';
import { progressText } from '../../domain/states';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { Badge, SelectionMarker } from '../../ui';
import { Thumb } from './Thumbs';

interface SleevePageProps {
  row: LibraryRoll;
  idx: number;
  selected: boolean;
  /** With its border: the layout's, from its film (`pageWidths`). */
  width: number;
  /** False while the list flings past: its thumbnails wait. */
  still?: boolean;
}

/** Every page's film at one height, the page as wide as its film; the caption under it, two lines. */
export const SleevePage = memo(function SleevePage({ row, idx, selected, width, still = true }: SleevePageProps) {
  const openSleeve = useApp.getState().openSleeve;
  const { roll, frames, offline, info, format: F } = row;
  const scan = row.scan?.id;
  const variant = row.variant?.id;
  const strips = sleeveRows(frames, F.per);
  // Its size is the library layout's: the film's height and its own width, then the caption.
  return (
    <div
      data-component="SleevePage"
      data-roll-row={idx}
      aria-current={selected || undefined}
      onClick={() => openSleeve(roll.id, idx)}
      className="flex flex-none cursor-pointer flex-col"
      style={{ gap: SLEEVES.captionGap, width }}
    >
      <div
        className={cn(
          'flex items-center justify-center overflow-hidden border bg-raised',
          selected ? 'border-line-emphasis' : 'border-line-page hover:border-line-strong',
        )}
        style={{ height: SLEEVES.film + 2 * (SLEEVES.pad + 1), padding: SLEEVES.pad }}
      >
        <div className="flex w-full flex-col" style={{ gap: SLEEVES.stripGap }}>
          {strips.map((strip, r) => (
            <div key={r} className="flex bg-film-base" style={{ gap: SLEEVES.thumbGap, padding: SLEEVES.stripPad }}>
              {scan &&
                variant &&
                strip.frames.map(({ f }) => (
                  <Thumb
                    key={f.id}
                    scan={scan}
                    variant={variant}
                    frame={f}
                    aspect={F.ar}
                    lazy
                    still={still}
                    className="flex-1"
                  />
                ))}
              {Array.from({ length: strip.pads }, (_, z) => (
                <div key={`pad${z}`} className="flex-1" style={{ aspectRatio: F.ar }} />
              ))}
            </div>
          ))}
        </div>
      </div>
      <div className="flex min-w-0 flex-col justify-between" style={{ height: SLEEVES.caption }}>
        <div className="flex min-w-0 items-baseline gap-2">
          <SelectionMarker on={selected} className="w-auto" />
          <span
            title={roll.name}
            className={cn('min-w-0 truncate font-semibold', selected ? 'text-fg' : 'text-fg-secondary')}
          >
            {roll.name}
          </span>
          {offline && (
            <Badge size="xs" className="flex-none">
              OFFLINE
            </Badge>
          )}
        </div>
        <div className="flex min-w-0 items-baseline gap-2">
          <span
            className="min-w-0 flex-[0_4_auto] truncate text-small text-fg-tertiary"
            title={info.seqText ? `Roll ${info.seqText} shot on ${showDay(roll.shot.start)}` : undefined}
          >
            {[shotText(roll.shot), info.seqText].filter(Boolean).join(' · ')}
          </span>
          <div className="flex-1" />
          <span className="min-w-0 truncate font-mono text-meta whitespace-nowrap text-fg-tertiary">
            {progressText(frames.map((f) => f.state))}
          </span>
        </div>
      </div>
    </div>
  );
});
