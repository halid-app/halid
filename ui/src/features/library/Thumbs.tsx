import { memo } from 'react';
import type { ScanId, VariantId } from '../../backend/contract.gen';
import { backend, type Picture } from '../../backend';
import type { FormatSpec } from '../../domain/formats';
import type { FrameSummary } from '../../domain/rolls';
import { EdgeLabel, FilmStrip, StripFrame } from '../../ui';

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
