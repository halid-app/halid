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
  /** False while the list flings past: its thumbnails wait. */
  still?: boolean;
}

/** Every page has the same aspect, the film centred, so rows line up across formats. */
export const SleevePage = memo(function SleevePage({ row, idx, selected, still = true }: SleevePageProps) {
  const openSleeve = useApp.getState().openSleeve;
  const { roll, frames, offline, info, format: F } = row;
  const scan = row.scan?.id;
  const variant = row.variant?.id;
  const strips = sleeveRows(frames, F.per);
  // Film width as a share of the page, so tall and wide formats both fit.
  const cr = (F.per * F.ar) / (strips.length * 1.08);
  const width = `${Math.min(94, (cr / SLEEVES.aspect) * 90).toFixed(1)}%`;
  // Its height is the library layout's: the page at its aspect, then the caption.
  return (
    <div
      data-component="SleevePage"
      data-roll-row={idx}
      aria-current={selected || undefined}
      onClick={() => openSleeve(roll.id, idx)}
      className="flex cursor-pointer flex-col"
      style={{ gap: SLEEVES.captionGap }}
    >
      <div
        className={cn(
          'flex min-h-0 items-center justify-center overflow-hidden border bg-raised p-2.5',
          selected ? 'border-line-emphasis' : 'border-line-page hover:border-line-strong',
        )}
        style={{ aspectRatio: SLEEVES.aspect }}
      >
        <div className="flex flex-col gap-1.75" style={{ width }}>
          {strips.map((strip, r) => (
            <div key={r} className="flex gap-0.75 bg-film-base p-1">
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
      <div className="flex min-w-0 items-baseline gap-2" style={{ height: SLEEVES.caption }}>
        <SelectionMarker on={selected} className="w-auto" />
        <span
          title={roll.name}
          className={cn('min-w-0 truncate font-semibold', selected ? 'text-fg' : 'text-fg-secondary')}
        >
          {roll.name}
        </span>
        <span
          className="min-w-0 flex-[0_4_auto] truncate text-small text-fg-tertiary"
          title={info.seqText ? `Roll ${info.seqText} shot on ${showDay(roll.shot.start)}` : undefined}
        >
          {[shotText(roll.shot), info.seqText].filter(Boolean).join(' · ')}
        </span>
        {offline && (
          <Badge size="xs" className="flex-none">
            OFFLINE
          </Badge>
        )}
        <div className="flex-1" />
        <span className="flex-none font-mono text-meta whitespace-nowrap text-fg-tertiary">
          {progressText(frames.map((f) => f.state))}
        </span>
      </div>
    </div>
  );
});
