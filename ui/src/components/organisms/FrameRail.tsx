import { memo, useMemo } from 'react';
import { assess } from '../../domain/exposure';
import { correctionsText } from '../../domain/steps';
import type { Frame } from '../../domain/types';
import { cn } from '../../lib/cn';
import { histogram } from '../../mock/preview';
import { MeterMark, StateBadge } from '../atoms';
import type { StripItem } from './FilmStrip';

interface FrameCaptionProps {
  bw: boolean;
  frame: Frame;
  index: number;
  active: boolean;
  width: number;
  /**
   * `grid` (Overview): state badge and EV only, since the corrections sit in
   * the edge print. `focus` (Strip, Single): badge · corrections · EV.
   */
  layout: 'grid' | 'focus';
  onClick: (i: number) => void;
}

/** One line, 18px high: the state on the left, the frame's EV on the right. */
const FrameCaption = memo(function FrameCaption({
  bw,
  frame,
  index,
  active,
  width,
  layout,
  onClick,
}: FrameCaptionProps) {
  const hist = useMemo(() => histogram({ bw }, frame, false), [bw, frame]);
  const verdict = assess(hist);
  const corrections = correctionsText({ bw }, frame.steps);
  const title = `Frame ${frame.n} · ${frame.state} · ${verdict.text}`;
  return (
    <div
      data-component="FrameCaption"
      onClick={() => onClick(index)}
      title={layout === 'focus' && corrections ? `${title} · ${corrections}` : title}
      className={cn(
        'flex h-[18px] min-w-0 flex-none cursor-pointer items-center gap-2 overflow-hidden rounded-[1px]',
        active ? 'bg-press shadow-[0_0_0_4px_var(--color-press)]' : 'bg-transparent',
      )}
      style={{ width }}
    >
      <StateBadge state={frame.state} />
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
      <MeterMark ev={hist.ev} warn={verdict.warn} />
    </div>
  );
});

interface FrameRailProps {
  bw: boolean;
  items: StripItem[];
  width: number;
  gap: number;
  layout: 'grid' | 'focus';
  onFrameClick: (i: number) => void;
}

/** The caption bar 6px under a Review strip, on its own #0b0b0b ground. */
export function FrameRail({ bw, items, width, gap, layout, onFrameClick }: FrameRailProps) {
  return (
    <div data-component="FrameRail" className="mt-1.5 flex bg-app" style={{ gap, padding: `7px ${gap}px` }}>
      {items.map(({ frame, index, active = false }) => (
        <FrameCaption
          key={frame.n}
          bw={bw}
          frame={frame}
          index={index}
          active={active}
          width={width}
          layout={layout}
          onClick={onFrameClick}
        />
      ))}
    </div>
  );
}
