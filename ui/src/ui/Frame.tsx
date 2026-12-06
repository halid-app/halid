import { memo, useState, type CSSProperties, type MouseEventHandler } from 'react';
import { cn } from '../lib/cn';
import type { Picture } from '../backend';
import type { Crop, RenderStats } from '../backend/contract.gen';

interface FrameProps {
  picture: Picture;
  dim?: boolean;
  width?: number;
  height?: number;
  aspect?: number;
  /** Never orange: the accent must not touch a photo. */
  active?: boolean;
  lazy?: boolean;
  dataRole?: string;
  title?: string;
  className?: string;
  style?: CSSProperties;
  onClick?: MouseEventHandler;
  onDoubleClick?: MouseEventHandler;
  onShown?: (img: HTMLImageElement) => void;
  /** A new one each time a render lands: a picture that wasn't there yet is asked for again then. */
  latestRender?: RenderStats | null;
  /** The placeholder's own, as a camera's preview is turned like the output. */
  placeholderClassName?: string;
  /** Each new picture starts see-through over its placeholder: Edit's tile shows first after a change, then its detail. */
  progressive?: boolean;
}

const at = (inset: Crop | undefined): CSSProperties | undefined =>
  inset && {
    left: `${inset.x * 100}%`,
    top: `${inset.y * 100}%`,
    width: `${inset.w * 100}%`,
    height: `${inset.h * 100}%`,
  };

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
  placeholderClassName,
  progressive = false,
}: FrameProps) {
  // A fallback is fetched only once its picture can't be.
  const [failed, setFailed] = useState<string | null>(null);
  // A new element each attempt: WebKit fetches a URL that failed again, and one that loaded from memory.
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
          className={cn('absolute inset-0 size-full object-cover', placeholderClassName)}
          style={{ opacity: dim ? 0.28 : 1 }}
        />
      )}
      <img
        // The same element: WebKit paints the picture on show until the next has loaded, then swaps it in one paint.
        key={under && progressive ? `${attempt}:${picture.src}` : `${attempt}:picture`}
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
