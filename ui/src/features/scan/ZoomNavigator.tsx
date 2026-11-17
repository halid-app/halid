import type { MouseEvent } from 'react';
import type { Picture } from '../../backend';
import type { Crop, RenderStats } from '../../backend/contract.gen';
import { drag } from '../../lib/drag';
import tokens from '../../styles/design-tokens.json';
import { Frame } from '../../ui';

interface ZoomNavigatorProps {
  picture: Picture;
  /** The output's width over its height. */
  aspect: number;
  /** The part of the frame the light table shows. */
  visible: Crop;
  /** Centre the view on this point of the frame. */
  onCentre: (centre: [number, number]) => void;
  /** The frame's latest render: a picture that wasn't there yet is asked for again when one lands. */
  latestRender?: RenderStats | null;
}

/**
 * The whole frame, small, with the part on show outlined, while zoomed in
 * past the light table (FR-VIEW-03): click or drag to move around.
 */
export function ZoomNavigator({ picture, aspect, visible, onCentre, latestRender }: ZoomNavigatorProps) {
  const w = Math.min(tokens.size.zoomNavigatorMax, 110 * aspect);
  const h = w / aspect;
  const down = (e: MouseEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    const box = e.currentTarget.getBoundingClientRect();
    const at = (ev: { clientX: number; clientY: number }) =>
      onCentre([(ev.clientX - box.left) / box.width, (ev.clientY - box.top) / box.height]);
    at(e);
    drag(at);
  };
  return (
    <div
      data-component="ZoomNavigator"
      title="Drag to move around"
      onMouseDown={down}
      className="absolute right-[14px] bottom-3 z-[4] cursor-pointer overflow-hidden border border-line-strong bg-app"
      style={{ width: w, height: h }}
    >
      <Frame
        picture={picture}
        width={w}
        height={h}
        className="absolute inset-0 opacity-70"
        latestRender={latestRender}
      />
      <div
        className="absolute border border-on-photo outline outline-1 outline-on-photo-outline"
        style={{
          left: `${visible.x * 100}%`,
          top: `${visible.y * 100}%`,
          width: `${visible.w * 100}%`,
          height: `${visible.h * 100}%`,
        }}
      />
    </div>
  );
}
