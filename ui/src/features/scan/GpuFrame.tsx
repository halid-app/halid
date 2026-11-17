// Edit's frame drawn by the GPU (FR-VIEW-05): the app's one canvas, moved
// in here, drawn again on every revision and before; the frame's tile
// shows until the first draw.
import { useEffect, useEffectEvent, useMemo, useRef, useState } from 'react';
import type { FrameRef, Picture } from '../../backend';
import type { BeforeShows, FrameView } from '../../backend/contract.gen';
import { shown } from '../../backend/latency';
import { tileScale } from '../../domain/zoom';
import { gpuFrame } from '../../gpu/frame';
import { SETTLE_MS, useSettled } from '../../lib/settled';
import { Frame } from '../../ui';

interface GpuFrameProps {
  frame: FrameView;
  frameRef: FrameRef;
  before: BeforeShows | null;
  /** Its size on screen, in CSS pixels. */
  width: number;
  height: number;
  /** Until the first draw. */
  placeholder: Picture;
  /** Drawn, from a density this many pixels across and down. Stable, as a state setter is. */
  onShown?: (size: [number, number]) => void;
  /** The whole frame is on screen (fit): once it settles, drawn from a sharp density (§9.4). */
  sharp?: boolean;
}

export function GpuFrame({ frame, frameRef, before, width, height, placeholder, onShown, sharp }: GpuFrameProps) {
  const box = useRef<HTMLDivElement>(null);
  const [drawn, setDrawn] = useState(false);
  const dpr = window.devicePixelRatio || 1;
  const [dw, dh] = [Math.round(width * dpr), Math.round(height * dpr)];
  const display = useMemo(() => ({ width: dw, height: dh }), [dw, dh]);

  useEffect(() => {
    const el = box.current;
    return el ? gpuFrame().attach(el) : undefined;
  }, []);

  // Drawn at the display's size as it is: a new size is the resize effect's.
  const draw = useEffectEvent(() =>
    gpuFrame().draw({ ref: frameRef, density: frame.density, rev: frame.rev, before }, display),
  );
  // A frame not yet rendered has no density: it is tried again once it has stats.
  const rendered = !!frame.stats;
  useEffect(() => {
    let live = true;
    draw()
      .then((done) => {
        if (!done || !live) return;
        setDrawn(true);
        shown(frame.id, 'detail');
        onShown?.(gpuFrame().densitySize());
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [frameRef, frame.id, frame.density, frame.rev, before, rendered, onShown]);

  useEffect(() => gpuFrame().resize(display), [display]);

  // Fit's sharp density (§9.4), at the canvas's device pixels, once the
  // frame on show and its size have settled, when its detail density has
  // fewer than twice the pixels the screen shows. It comes whole;
  // corrections then draw from it at once. Then the next frame's is fetched
  // ahead.
  const shape = `${frameRef.scan}/${frameRef.variant}/${frameRef.frame}?${frame.density}|${display.width}|${display.height}`;
  const settled = useSettled(shape, SETTLE_MS);
  const output = frame.layout?.outputSize[0];
  // The shape names the frame, its density and its size; the rest only says what to draw again.
  const sharpen = useEffectEvent((output: number) => {
    if (settled !== shape) return;
    const detail = gpuFrame().detailWidth(frameRef, frame.density);
    // At the canvas's own pixels, so it shows one to one.
    const needed = detail !== null && tileScale(display.width / output, detail / output) !== null;
    void gpuFrame()
      .settled(
        { ref: frameRef, density: frame.density, rev: frame.rev, before },
        needed ? { w: display.width, h: display.height } : null,
        display,
      )
      .then((done) => done && onShown?.(gpuFrame().densitySize()));
  });
  useEffect(() => {
    if (sharp && drawn && output) sharpen(output);
  }, [sharp, drawn, settled, output]);

  return (
    <div className="relative overflow-hidden" style={{ width, height }}>
      {!drawn && (
        <Frame
          picture={placeholder}
          width={width}
          height={height}
          style={{ outline: 'none' }}
          latestRender={frame.stats}
        />
      )}
      <div ref={box} className="absolute inset-0" style={{ visibility: drawn ? 'visible' : 'hidden' }} />
    </div>
  );
}
