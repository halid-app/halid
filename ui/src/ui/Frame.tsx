import { memo, useState, type CSSProperties, type MouseEventHandler } from 'react';
import { cn } from '../lib/cn';
import type { Picture } from '../backend';
import type { Crop, RenderStats } from '../backend/contract.gen';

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
   * accent must not touch a photo.
   */
  active?: boolean;
  /** One of many thumbnails: loaded when near the screen, decoded off the main thread. */
  lazy?: boolean;
  /** What it is where it's one of several (`data-role`): "full-res", a tile of Edit's zoomed frame. */
  dataRole?: string;
  title?: string;
  className?: string;
  style?: CSSProperties;
  onClick?: MouseEventHandler;
  onDoubleClick?: MouseEventHandler;
  /** Its image has been decoded. */
  onShown?: (img: HTMLImageElement) => void;
  /**
   * The frame's latest render, by its statistics: a new one each time a
   * render lands. A picture that wasn't there when asked for (its render
   * not made in time) is asked for again then.
   */
  latestRender?: RenderStats | null;
}

/** Where a picture's image sits: all of the frame, or the part the mock's capture puts it in. */
const at = (inset: Crop | undefined): CSSProperties | undefined =>
  inset && {
    left: `${inset.x * 100}%`,
    top: `${inset.y * 100}%`,
    width: `${inset.w * 100}%`,
    height: `${inset.h * 100}%`,
  };

/** One photo: the image, and (in the mock) its faked look and colour tint. */
export const Frame = memo(function Frame({
  picture,
  dim = false,
  width,
  height,
  aspect,
  active = false,
  lazy = false,
  dataRole,
  title,
  className,
  style,
  onClick,
  onDoubleClick,
  onShown,
  latestRender,
}: FrameProps) {
  // A fallback is fetched only once its picture can't be.
  const [failed, setFailed] = useState<string | null>(null);
  // Asked for again, a picture gets a new element: WebKit fetches a URL
  // that failed once more, and one that loaded comes from memory.
  const [attempt, setAttempt] = useState(0);
  const [render, setRender] = useState(latestRender);
  if (render !== latestRender) {
    setRender(latestRender);
    if (failed === picture.src) {
      setFailed(null);
      setAttempt(attempt + 1);
    }
  }
  const under = picture.placeholder ?? (failed === picture.src ? picture.fallback : undefined);
  return (
    <div
      data-component="Frame"
      data-role={dataRole}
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
      {picture.backdrop && <img src={picture.backdrop} alt="" className="absolute inset-0 size-full" />}
      {under && (
        <img
          key={attempt}
          src={under}
          alt=""
          loading={lazy ? 'lazy' : undefined}
          decoding={lazy ? 'async' : undefined}
          className="absolute inset-0 size-full object-cover"
          style={{ opacity: dim ? 0.28 : 1 }}
        />
      )}
      <img
        // Over a placeholder, a new image starts out see-through, so the
        // placeholder shows until it has loaded (Edit: the tile, then the detail).
        key={under ? `${attempt}:${picture.src}` : attempt}
        src={picture.src || undefined}
        alt=""
        loading={lazy ? 'lazy' : undefined}
        decoding={lazy ? 'async' : undefined}
        // A preview that isn't there (yet) leaves the placeholder showing, or brings the fallback.
        onError={(e) => {
          e.currentTarget.style.visibility = 'hidden';
          setFailed(picture.src);
        }}
        onLoad={(e) => {
          e.currentTarget.style.visibility = 'visible';
          onShown?.(e.currentTarget);
        }}
        className="absolute inset-0 size-full object-cover"
        style={{ filter: picture.filter, opacity: dim ? 0.28 : 1, ...at(picture.inset) }}
      />
      {picture.tint && (
        <div
          className="pointer-events-none absolute inset-0 mix-blend-multiply"
          style={{ background: picture.tint, ...at(picture.inset) }}
        />
      )}
    </div>
  );
});
