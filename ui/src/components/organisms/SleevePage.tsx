import { memo } from 'react';
import type { RollEntry, ScanId, VariantId } from '../../backend/contract.gen';
import { fmt } from '../../domain/formats';
import type { FrameSummary } from '../../domain/rolls';
import { countAccepted } from '../../domain/states';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { Badge, SelectionMarker } from '../atoms';
import { Thumb } from './FilmStrip';

/** A roll's frames cut into sleeve rows, padded so short rows keep their width. */
export function sleeveRows(frames: readonly FrameSummary[], per: number) {
  const rows: { frames: { f: FrameSummary; i: number }[]; pads: number }[] = [];
  for (let k = 0; k < frames.length; k += per) {
    const chunk = frames.slice(k, k + per).map((f, j) => ({ f, i: k + j }));
    rows.push({ frames: chunk, pads: per - chunk.length });
  }
  return rows;
}

const PAGE_AR = 1.2;

interface SleevePageProps {
  roll: RollEntry;
  scan: ScanId | undefined;
  variant: VariantId | undefined;
  frames: FrameSummary[];
  offline: boolean;
  idx: number;
  selected: boolean;
  seqText: string;
}

/**
 * One binder page in the sleeves view. Every page has a fixed 1.2 aspect
 * ratio with the film centred, so rows line up across formats.
 */
export const SleevePage = memo(function SleevePage({
  roll,
  scan,
  variant,
  frames,
  offline,
  idx,
  selected,
  seqText,
}: SleevePageProps) {
  const openSleeve = useApp.getState().openSleeve;
  const F = fmt(roll.format);
  const rows = sleeveRows(frames, F.per);
  // Film width as a share of the page, so tall and wide formats both fit.
  const cr = (F.per * F.ar) / (rows.length * 1.08);
  const width = `${Math.min(94, (cr / PAGE_AR) * 90).toFixed(1)}%`;
  return (
    <div
      data-component="SleevePage"
      data-roll-row={idx}
      onClick={() => openSleeve(roll.id, idx)}
      className="flex cursor-pointer flex-col gap-2.5"
    >
      <div
        className={cn(
          'flex aspect-[1.2] min-h-0 items-center justify-center overflow-hidden border bg-raised p-2.5',
          selected ? 'border-line-emphasis' : 'border-line-page hover:border-line-strong',
        )}
      >
        <div className="flex flex-col gap-[7px]" style={{ width }}>
          {rows.map((row, r) => (
            <div key={r} className="flex gap-[3px] bg-film-base p-1">
              {scan &&
                variant &&
                row.frames.map(({ f }) => (
                  <Thumb key={f.id} scan={scan} variant={variant} frame={f} aspect={F.ar} lazy className="flex-1" />
                ))}
              {Array.from({ length: row.pads }, (_, z) => (
                <div key={`pad${z}`} className="flex-1" style={{ aspectRatio: F.ar }} />
              ))}
            </div>
          ))}
        </div>
      </div>
      <div className="flex min-w-0 items-baseline gap-2">
        <SelectionMarker on={selected} className="w-auto" />
        <span className={cn('font-semibold whitespace-nowrap', selected ? 'text-fg' : 'text-fg-soft')}>
          {roll.name}
        </span>
        <span className="font-mono text-[11px] text-fg-muted">{seqText}</span>
        {offline && <Badge size="xs">OFFLINE</Badge>}
        <div className="flex-1" />
        <span className="font-mono text-[11.5px] text-fg-tertiary">
          {countAccepted(frames.map((f) => f.state))}/{frames.length} accepted
        </span>
      </div>
    </div>
  );
});
