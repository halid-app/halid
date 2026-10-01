import { memo, useMemo, type ReactNode } from 'react';
import type { FormatKey, Frame as FrameData } from '../../domain/types';
import { cn } from '../../lib/cn';
import { look, photoUrl } from '../../mock/preview';
import { Frame, SprocketBand } from '../atoms';
import { EdgePrint } from '../molecules';

export interface StripItem {
  frame: FrameData;
  /** Index in the roll, passed back to click handlers. */
  index: number;
  active?: boolean;
}

interface FilmStripProps {
  roll: { id: string; format: FormatKey; bw: boolean };
  items: StripItem[];
  width: number;
  height: number;
  gap: number;
  /** 35mm perforations; 120 has a plain edge. */
  sprockets: boolean;
  /**
   * `thumb`: library and roll-page strips (small print, no active marking).
   * `review`: Review strips, with the active frame outlined and marked in
   * the edge print.
   */
  variant?: 'thumb' | 'review';
  /** Show the active frame's before (auto) look while `\` is held. */
  before?: boolean;
  big?: boolean;
  lazy?: boolean;
  frameTitle?: string;
  /** Right-hand edge text per frame; defaults to "12A". */
  edgeRight?: (f: FrameData) => string;
  /** Centred edge text per frame (the Overview's corrections). */
  edgeMiddle?: (f: FrameData) => string;
  onFrameClick?: (index: number) => void;
  onFrameDoubleClick?: (index: number) => void;
  /** Rendered under the film (the Review caption rail). */
  children?: ReactNode;
  className?: string;
}

interface FilmFrameProps {
  rollId: string;
  format: FormatKey;
  bw: boolean;
  frame: FrameData;
  index: number;
  active: boolean;
  outline: boolean;
  before: boolean;
  width: number;
  height: number;
  big: boolean;
  lazy: boolean;
  title?: string;
  onClick?: (index: number) => void;
  onDoubleClick?: (index: number) => void;
}

const FilmFrame = memo(function FilmFrame(p: FilmFrameProps) {
  const lk = useMemo(() => look({ bw: p.bw }, p.frame, p.active && p.before), [p.bw, p.frame, p.active, p.before]);
  return (
    <Frame
      src={photoUrl({ id: p.rollId, format: p.format }, p.frame, p.big)}
      look={lk}
      width={p.width}
      height={p.height}
      active={p.outline}
      lazy={p.lazy}
      title={p.title}
      onClick={
        p.onClick
          ? (e) => {
              e.stopPropagation();
              p.onClick?.(p.index);
            }
          : undefined
      }
      onDoubleClick={p.onDoubleClick ? () => p.onDoubleClick?.(p.index) : undefined}
    />
  );
});

export function FilmStrip({
  roll,
  items,
  width,
  height,
  gap,
  sprockets,
  variant = 'thumb',
  before = false,
  big = false,
  lazy = false,
  frameTitle,
  edgeRight,
  edgeMiddle,
  onFrameClick,
  onFrameDoubleClick,
  children,
  className,
}: FilmStripProps) {
  const review = variant === 'review';
  const pitch = (width + gap) / 8;
  const frames = items.map(({ frame, index, active = false }) => (
    <FilmFrame
      key={frame.n}
      rollId={roll.id}
      format={roll.format}
      bw={roll.bw}
      frame={frame}
      index={index}
      active={active}
      outline={review && active}
      before={before}
      width={width}
      height={height}
      big={big}
      lazy={lazy}
      title={frameTitle}
      onClick={onFrameClick}
      onDoubleClick={onFrameDoubleClick}
    />
  ));
  const labels = items.map(({ frame, active }) => ({
    n: frame.n,
    active: review && active,
    right: edgeRight?.(frame),
    middle: edgeMiddle?.(frame),
  }));

  if (!review) {
    return (
      <div
        data-component="FilmStrip"
        className={cn('inline-flex flex-col bg-film-base', className)}
        style={{ padding: `0 ${gap}px` }}
      >
        {sprockets ? <SprocketBand pitch={pitch} /> : <div className="h-2" />}
        <div className="flex" style={{ gap }}>
          {frames}
        </div>
        {sprockets && <SprocketBand pitch={pitch} />}
        <EdgePrint labels={labels} width={width} gap={gap} />
      </div>
    );
  }
  return (
    <div data-component="FilmStrip" className={cn('flex flex-col', className)}>
      {sprockets ? <SprocketBand pitch={pitch} base /> : <div className="h-2.5 bg-film-base" />}
      <div className="flex bg-film-base" style={{ gap, padding: `0 ${gap}px` }}>
        {frames}
      </div>
      {sprockets && <SprocketBand pitch={pitch} base />}
      <EdgePrint labels={labels} width={width} gap={gap} pad={gap} variant="review" className="bg-film-base" />
      {children}
    </div>
  );
}
