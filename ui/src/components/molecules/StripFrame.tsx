// A frame in its place on a strip: Review's, and the thumbnails' in the
// library, on the roll page and in the sleeves (SPEC §5.1). The place has
// the format's shape; the picture shows whole in it at its own.
import { memo, useState, type MouseEventHandler } from 'react';
import type { Picture } from '../../backend';
import { placed, shownOutput, type Size } from '../../domain/shape';
import { cn } from '../../lib/cn';
import { Frame } from '../atoms';

/** The place: fixed pixels, or the format's aspect when the layout gives it its width. */
type Place = { width: number; height: number; aspect?: never } | { aspect: number; width?: never; height?: never };

type StripFrameProps = Place & {
  picture: Picture;
  /** The output's size, once the core has said it. Until then, and in its stead, the picture on show tells its shape. */
  output?: Size | null;
  dim?: boolean;
  active?: boolean;
  lazy?: boolean;
  title?: string;
  className?: string;
  onClick?: MouseEventHandler;
  onDoubleClick?: MouseEventHandler;
  onShown?: (img: HTMLImageElement) => void;
};

export const StripFrame = memo(function StripFrame({
  picture,
  output,
  width,
  height,
  aspect,
  dim,
  active,
  lazy,
  title,
  className,
  onClick,
  onDoubleClick,
  onShown,
}: StripFrameProps) {
  // The picture on show, in pixels, once it has loaded: its shape.
  const [drawn, setDrawn] = useState<[number, number] | null>(null);
  const place = aspect === undefined ? { w: width, h: height } : { w: aspect, h: 1 };
  const box = placed(shownOutput(output ?? place, drawn), place);
  const pct = (v: number) => `${v * 100}%`;
  return (
    <div
      data-component="StripFrame"
      title={title}
      onClick={onClick}
      onDoubleClick={onDoubleClick}
      className={cn('relative flex-none', (onClick || onDoubleClick) && 'cursor-pointer', className)}
      style={{ width, height, aspectRatio: aspect }}
    >
      <Frame
        picture={picture}
        dim={dim}
        active={active}
        lazy={lazy}
        className="absolute"
        style={{ left: pct(box.x), top: pct(box.y), width: pct(box.w), height: pct(box.h) }}
        onShown={(img) => {
          setDrawn([img.naturalWidth, img.naturalHeight]);
          onShown?.(img);
        }}
      />
    </div>
  );
});
