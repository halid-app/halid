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
  active?: boolean;
  className?: string;
  onClick?: (index: number) => void;
}

const WAITING: Picture = { src: '' };

export const Thumb = memo(function Thumb({
  scan,
  variant,
  frame,
  aspect,
  width,
  height,
  lazy,
  still = true,
  active,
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
      active={active}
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
  /** Right-hand edge text per frame; "12A" where it gives none. */
  edgeRight?: (f: FrameSummary) => string | undefined;
  /** False while a list flings past: neutral frames, nothing loaded. */
  still?: boolean;
  /** Its marked frame, as Review marks its active one. */
  active?: number;
  className?: string;
  onFrameClick?: (index: number) => void;
}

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
  active,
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
          active={i === active}
          onClick={onFrameClick}
        />
      )}
      label={(i) => (
        <EdgeLabel
          n={frames[i].index}
          width={width}
          right={edgeRight?.(frames[i])}
          active={i === active}
          skipped={frames[i].state === 'skipped'}
        />
      )}
    />
  );
});
