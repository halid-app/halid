import { memo, type CSSProperties, type MouseEventHandler } from 'react';
import { cn } from '../../lib/cn';
import type { Picture } from '../../backend';

interface FrameProps {
  picture: Picture;
  /** Skipped frames are dimmed. */
  dim?: boolean;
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
  /** Its image has been decoded. */
  onShown?: () => void;
}

/** One photo: the image, and (in the mock) its faked look and colour tint. */
export const Frame = memo(function Frame({
  picture,
  dim = false,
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
  onShown,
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
      {picture.placeholder && (
        <img
          src={picture.placeholder}
          alt=""
          draggable={false}
          loading={lazy ? 'lazy' : undefined}
          className="absolute inset-0 size-full object-cover"
          style={{ opacity: dim ? 0.28 : 1 }}
        />
      )}
      <img
        // Over a placeholder, a new image starts out see-through, so the
        // placeholder shows until it has loaded (Edit: the tile, then the detail).
        key={picture.placeholder ? picture.src : undefined}
        src={picture.src || undefined}
        alt=""
        draggable={false}
        loading={lazy ? 'lazy' : undefined}
        // A preview that isn't there (yet) leaves the placeholder showing.
        onError={(e) => (e.currentTarget.style.visibility = 'hidden')}
        onLoad={(e) => {
          e.currentTarget.style.visibility = 'visible';
          onShown?.();
        }}
        className="absolute inset-0 size-full object-cover"
        style={{ filter: picture.filter, opacity: dim ? 0.28 : 1 }}
      />
      {picture.tint && (
        <div className="pointer-events-none absolute inset-0 mix-blend-multiply" style={{ background: picture.tint }} />
      )}
    </div>
  );
});
