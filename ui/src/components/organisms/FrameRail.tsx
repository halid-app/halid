import { memo, useMemo } from 'react';
import type { FilmType, FrameId } from '../../backend/contract.gen';
import { assess, histogramData } from '../../domain/exposure';
import { checkCrop, stateLabel } from '../../domain/states';
import { correctionsText } from '../../domain/steps';
import { cn } from '../../lib/cn';
import { useFrame } from '../../store/hooks';
import { CheckCropNote, FrameProblemNote, MeterMark, RawMissingNote, StateBadge } from '../atoms';

interface FrameCaptionProps {
  id: FrameId;
  index: number;
  film: FilmType;
  active: boolean;
  width: number;
  /**
   * `grid` (Overview): state badge and EV only, since the corrections sit in
   * the edge print. `focus` (Strip, Single): badge · corrections · EV.
   */
  layout: 'grid' | 'focus';
  onClick: (i: number, extend: boolean) => void;
}

/** One line, 18px high: the state on the left, the frame's EV on the right. It follows its own frame. */
const FrameCaption = memo(function FrameCaption({
  id,
  index,
  film,
  active,
  width,
  layout,
  onClick,
}: FrameCaptionProps) {
  const frame = useFrame(id);
  const stats = frame?.stats;
  // Not rendered yet: no verdict to give.
  const verdict = useMemo(() => (stats ? assess(histogramData(stats)) : null), [stats]);
  if (!frame) return null;
  const corrections = correctionsText(film, frame.steps);
  const check = checkCrop(frame.edit);
  const title = [`Frame ${frame.index}`, stateLabel(frame.edit), check && 'CHECK CROP', verdict?.text]
    .filter(Boolean)
    .join(' · ');
  return (
    <div
      data-component="FrameCaption"
      onClick={(e) => onClick(index, e.shiftKey)}
      title={layout === 'focus' && corrections ? `${title} · ${corrections}` : title}
      className={cn(
        'flex h-[18px] min-w-0 flex-none cursor-pointer items-center gap-2 overflow-hidden rounded-[1px]',
        active ? 'bg-press shadow-[0_0_0_4px_var(--color-press)]' : 'bg-transparent',
      )}
      style={{ width }}
    >
      <StateBadge edit={frame.edit} />
      {frame.missing && <RawMissingNote />}
      {frame.problem && <FrameProblemNote problem={frame.problem} />}
      {check && <CheckCropNote />}
      {layout === 'focus' && (
        // The corrections are the first to be cut off when space is tight.
        <span
          data-component="StepReadout"
          className={cn(
            'min-w-0 flex-1 truncate font-mono text-[11px] font-medium tabular-nums',
            corrections ? 'text-accent' : 'text-fg-faint',
          )}
        >
          {corrections || '—'}
        </span>
      )}
      {stats && verdict && <MeterMark ev={stats.ev} warn={verdict.warn} />}
    </div>
  );
});

interface FrameRailProps {
  ids: readonly FrameId[];
  /** The position of the first in the scan, from 0. */
  first: number;
  active: number;
  film: FilmType;
  width: number;
  gap: number;
  layout: 'grid' | 'focus';
  onFrameClick: (i: number, extend: boolean) => void;
}

/** The caption bar 6px under a Review strip, on its own #0b0b0b ground. */
export function FrameRail({ ids, first, active, film, width, gap, layout, onFrameClick }: FrameRailProps) {
  return (
    <div data-component="FrameRail" className="mt-1.5 flex bg-app" style={{ gap, padding: `7px ${gap}px` }}>
      {ids.map((id, j) => (
        <FrameCaption
          key={id}
          id={id}
          index={first + j}
          film={film}
          active={first + j === active}
          width={width}
          layout={layout}
          onClick={onFrameClick}
        />
      ))}
    </div>
  );
}
