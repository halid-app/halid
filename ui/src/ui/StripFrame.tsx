// A frame in its place on a strip: Review's, and the thumbnails' in the
// library, on the roll page and in the sleeves (SPEC §5.1). The place has
// the format's shape; the picture shows whole in it at its own.
import { memo, useState, type MouseEventHandler } from 'react';
import type { Picture } from '../backend';
import type { RenderStats } from '../backend/contract.gen';
import { pictureBox, placed, sameShape, shownOutput, type Size } from '../domain/shape';
import { cn } from '../lib/cn';
import { Frame } from './Frame';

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
  /** The frame's latest render: a picture that wasn't there yet is asked for again when one lands. */
  latestRender?: RenderStats | null;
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
  latestRender,
}: StripFrameProps) {
  const place = aspect === undefined ? { w: width, h: height } : { w: aspect, h: 1 };
  const latest = output ?? place;
  // The picture on show, in pixels once it has loaded, and the frame's own
  // shape until then: a picture of the shape it has sets nothing, so a
  // screen of thumbnails arriving renders no frame again. Only one of
  // another shape does (a portrait frame in a landscape place).
  const [drawn, setDrawn] = useState<readonly [number, number]>(() => [latest.w, latest.h]);
  const shape = shownOutput(latest, drawn);
  // In a place of known pixels, on whole device pixels: a picture asked for at its box shows one to one.
  const fixed = aspect === undefined ? pictureBox(shape, place, window.devicePixelRatio || 1) : null;
  const box = placed(shape, place);
  const pct = (v: number) => `${v * 100}%`;
  const at = fixed
    ? { left: fixed.x.at, top: fixed.y.at, width: fixed.x.size, height: fixed.y.size }
    : { left: pct(box.x), top: pct(box.y), width: pct(box.w), height: pct(box.h) };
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
        style={at}
        latestRender={latestRender}
        onShown={(img) => {
          const next = [img.naturalWidth, img.naturalHeight] as const;
          setDrawn((d) => (sameShape({ w: d[0], h: d[1] }, { w: next[0], h: next[1] }) ? d : next));
          onShown?.(img);
        }}
      />
    </div>
  );
});
