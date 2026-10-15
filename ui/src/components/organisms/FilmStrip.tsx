import { Fragment, memo, type ReactNode } from 'react';
import type { ScanId, VariantId } from '../../backend/contract.gen';
import { backend, type Picture } from '../../backend';
import type { FormatSpec } from '../../domain/formats';
import { THUMB_STRIP } from '../../domain/libraryLayout';
import type { FrameSummary } from '../../domain/rolls';
import { cn } from '../../lib/cn';
import { SprocketBand } from '../atoms';
import { EdgeLabel, EdgePrint, StripFrame } from '../molecules';

interface FilmStripProps {
  /** One key per frame, in order. */
  keys: readonly string[];
  width: number;
  gap: number;
  /** 35mm perforations; 120 has a plain edge. */
  sprockets: boolean;
  /**
   * `thumb`: library and roll-page strips (small print, no active marking).
   * `review`: Review strips, on the film base edge to edge.
   */
  variant?: 'thumb' | 'review';
  /** The photo of frame `i`. */
  frame: (i: number) => ReactNode;
  /** Its print along the edge: an `EdgeLabel`. */
  label: (i: number) => ReactNode;
  /** Rendered under the film (the Review caption rail). */
  children?: ReactNode;
  className?: string;
}

/** A length of film: the frames on the base, the sprockets and the edge print. Each frame draws itself. */
export function FilmStrip({
  keys,
  width,
  gap,
  sprockets,
  variant = 'thumb',
  frame,
  label,
  children,
  className,
}: FilmStripProps) {
  const pitch = (width + gap) / 8;
  const frames = keys.map((k, i) => <Fragment key={k}>{frame(i)}</Fragment>);
  const labels = keys.map((k, i) => <Fragment key={k}>{label(i)}</Fragment>);

  if (variant === 'thumb') {
    // Its height is the library layout's (thumbStripHeight).
    return (
      <div
        data-component="FilmStrip"
        className={cn('inline-flex flex-col bg-film-base', className)}
        style={{ padding: `0 ${gap}px` }}
      >
        {sprockets ? (
          <SprocketBand pitch={pitch} height={THUMB_STRIP.sprockets} />
        ) : (
          <div style={{ height: THUMB_STRIP.plainEdge }} />
        )}
        <div className="flex" style={{ gap }}>
          {frames}
        </div>
        {sprockets && <SprocketBand pitch={pitch} height={THUMB_STRIP.sprockets} />}
        <EdgePrint gap={gap} height={THUMB_STRIP.edgePrint}>
          {labels}
        </EdgePrint>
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
      <EdgePrint gap={gap} pad={gap} variant="review" className="bg-film-base">
        {labels}
      </EdgePrint>
      {children}
    </div>
  );
}

interface ThumbProps {
  scan: ScanId;
  variant: VariantId;
  frame: FrameSummary;
  aspect: number;
  width?: number;
  height?: number;
  lazy?: boolean;
  /** False while a list flings past: a neutral frame, nothing loaded. */
  still?: boolean;
  className?: string;
  onClick?: (index: number) => void;
}

/** What a thumbnail shows while a list flings past it. */
const WAITING: Picture = { src: '' };

/** A thumbnail of any variant's frame (library, roll page, sleeves). */
export const Thumb = memo(function Thumb({
  scan,
  variant,
  frame,
  aspect,
  width,
  height,
  lazy,
  still = true,
  className,
  onClick,
}: ThumbProps) {
  const picture = still
    ? backend().previews.thumb({ scan, variant, frame: frame.id, index: frame.index }, frame.look)
    : WAITING;
  // Its place on the strip has the format's shape; the thumbnail shows its frame's own.
  const place = width && height ? { width, height } : { aspect };
  return (
    <StripFrame
      picture={picture}
      dim={frame.state === 'skipped'}
      {...place}
      lazy={lazy}
      className={className}
      onClick={
        onClick
          ? (e) => {
              e.stopPropagation();
              onClick(frame.index - 1);
            }
          : undefined
      }
    />
  );
});

interface ThumbStripProps {
  scan: ScanId;
  variant: VariantId;
  frames: readonly FrameSummary[];
  format: FormatSpec;
  width: number;
  height: number;
  gap: number;
  /** Right-hand edge text per frame; defaults to "12A". */
  edgeRight?: (f: FrameSummary) => string;
  /** False while a list flings past: neutral frames, nothing loaded. */
  still?: boolean;
  className?: string;
  onFrameClick?: (index: number) => void;
}

/** A variant's frames as thumbnails, from its scan's summary: the library and the roll page. */
export const ThumbStrip = memo(function ThumbStrip({
  scan,
  variant,
  frames,
  format,
  width,
  height,
  gap,
  edgeRight,
  still = true,
  className,
  onFrameClick,
}: ThumbStripProps) {
  return (
    <FilmStrip
      className={className}
      keys={frames.map((f) => f.id)}
      width={width}
      gap={gap}
      sprockets={format.sp}
      frame={(i) => (
        <Thumb
          scan={scan}
          variant={variant}
          frame={frames[i]}
          aspect={format.ar}
          width={width}
          height={height}
          lazy
          still={still}
          onClick={onFrameClick}
        />
      )}
      label={(i) => <EdgeLabel n={frames[i].index} width={width} right={edgeRight?.(frames[i])} />}
    />
  );
});
