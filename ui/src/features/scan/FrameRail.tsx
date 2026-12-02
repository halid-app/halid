import { memo, useMemo } from 'react';
import type { FilmType, FrameId } from '../../backend/contract.gen';
import { assess } from '../../domain/exposure';
import { checkCrop, stateLabel } from '../../domain/states';
import { correctionsText } from '../../domain/steps';
import { cn } from '../../lib/cn';
import { useData } from '../../store/data';
import { useFrame } from '../../store/hooks';
import { MeterMark } from './MeterMark';
import { StateBadge } from './StateBadge';
import { FrameNotes } from './FrameNotes';

interface FrameCaptionProps {
  id: FrameId;
  index: number;
  film: FilmType;
  active: boolean;
  width: number;
  /** `grid` (Overview) leaves the corrections out: they sit in the edge print. */
  layout: 'grid' | 'focus';
  onClick: (i: number, extend: boolean) => void;
}

/** One line, 18px high: the state on the left, the frame's EV on the right. It follows its own frame; narrow, the EV and then the notes drop, whole. */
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
  const offline = useData((d) => !!d.open?.offline);
  const stats = frame?.stats;
  const tone = frame?.verdict;
  // Not rendered yet: no verdict to give.
  const verdict = useMemo(() => (stats && tone ? assess(stats, tone) : null), [stats, tone]);
  if (!frame) return null;
  // Its tile shows the camera's negative until the conversion comes (FR-IMP-03); one that can't come says why in its notes.
  const converting = !stats && !offline && !frame.missing && !frame.problem;
  const corrections = correctionsText(film, frame.steps);
  const check = checkCrop(frame.edit);
  const title = [
    `Frame ${frame.index}`,
    stateLabel(frame.edit),
    check && 'CHECK CROP',
    converting ? 'Converting: the camera’s preview until it’s done' : verdict?.text,
  ]
    .filter(Boolean)
    .join(' · ');
  return (
    <div
      data-component="FrameCaption"
      onClick={(e) => onClick(index, e.shiftKey)}
      title={layout === 'focus' && corrections ? `${title} · ${corrections}` : title}
      className={cn(
        'flex h-4.5 min-w-0 flex-none cursor-pointer flex-wrap content-start items-center gap-x-2 overflow-hidden rounded-hairline py-px',
        active ? 'bg-press ring-4 ring-press' : 'bg-transparent',
      )}
      style={{ width }}
    >
      <StateBadge edit={frame.edit} />
      <FrameNotes frame={frame} />
      {layout === 'focus' && (
        // The corrections are the first to be cut off when space is tight.
        <span
          data-component="StepReadout"
          className={cn(
            'min-w-0 flex-1 basis-0 truncate font-mono text-caption font-medium tabular-nums',
            corrections ? 'text-accent' : 'text-fg-faint',
          )}
        >
          {corrections || '—'}
        </span>
      )}
      {stats && verdict ? (
        <MeterMark ev={stats.ev} warn={verdict.warn} />
      ) : (
        converting && (
          <span
            data-component="Converting"
            className="ml-auto flex-none pr-0.75 font-mono text-micro leading-none font-medium tracking-[.06em] whitespace-nowrap text-fg-muted"
          >
            CONVERTING
          </span>
        )
      )}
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
