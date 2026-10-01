import { memo, type CSSProperties, type MouseEventHandler } from 'react';
import { cn } from '../../lib/cn';
import type { Look } from '../../mock/preview';

interface FrameProps {
  src: string;
  look: Look;
  width?: number;
  height?: number;
  /** Size by aspect ratio instead of fixed pixels (sleeves, import grid). */
  aspect?: number;
  /**
   * The active frame's outline: 1px highlight, 3px out. Never orange: the
   * accent must not touch a photo (hard rule 3).
   */
  active?: boolean;
  lazy?: boolean;
  title?: string;
  className?: string;
  style?: CSSProperties;
  onClick?: MouseEventHandler;
  onDoubleClick?: MouseEventHandler;
}

/** One photo: the image, its faked look and colour tint. */
export const Frame = memo(function Frame({
  src,
  look,
  width,
  height,
  aspect,
  active = false,
  lazy = false,
  title,
  className,
  style,
  onClick,
  onDoubleClick,
}: FrameProps) {
  return (
    <div
      data-component="Frame"
      title={title}
      onClick={onClick}
      onDoubleClick={onDoubleClick}
      className={cn('relative flex-none overflow-hidden bg-panel', onClick && 'cursor-pointer', className)}
      style={{
        width,
        height,
        aspectRatio: aspect,
        outline: `1px solid ${active ? 'var(--color-highlight)' : 'transparent'}`,
        outlineOffset: 3,
        ...style,
      }}
    >
      <img
        src={src}
        alt=""
        draggable={false}
        loading={lazy ? 'lazy' : undefined}
        className="absolute inset-0 size-full object-cover"
        style={{ filter: look.filter, opacity: look.opacity }}
      />
      <div className="pointer-events-none absolute inset-0 mix-blend-multiply" style={{ background: look.tint }} />
    </div>
  );
});
