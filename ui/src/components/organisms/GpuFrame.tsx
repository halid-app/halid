// Edit's frame drawn by the GPU (FR-VIEW-05): the app's one canvas, moved
// in here, drawn again on every revision and before; the frame's tile
// shows until the first draw.
import { useEffect, useRef, useState } from 'react';
import type { FrameRef, Picture } from '../../backend';
import type { BeforeShows, FrameView } from '../../backend/contract.gen';
import { shown } from '../../backend/latency';
import { gpuFrame } from '../../gpu/frame';
import { Frame } from '../atoms';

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
}

export function GpuFrame({ frame, frameRef, before, width, height, placeholder, onShown }: GpuFrameProps) {
  const box = useRef<HTMLDivElement>(null);
  const [drawn, setDrawn] = useState(false);
  const dpr = window.devicePixelRatio || 1;
  const display = { width: Math.round(width * dpr), height: Math.round(height * dpr) };

  useEffect(() => {
    const el = box.current;
    return el ? gpuFrame().attach(el) : undefined;
  }, []);

  // A frame not yet rendered has no density: it is tried again once it has stats.
  const rendered = !!frame.stats;
  useEffect(() => {
    let live = true;
    gpuFrame()
      .draw({ ref: frameRef, density: frame.density, rev: frame.rev, before }, display)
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
    // The display size is the resize effect's.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [frameRef, frame.id, frame.density, frame.rev, before, rendered, onShown]);

  useEffect(() => gpuFrame().resize(display), [display.width, display.height]); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <div className="relative overflow-hidden" style={{ width, height }}>
      {!drawn && <Frame picture={placeholder} width={width} height={height} style={{ outline: 'none' }} />}
      <div ref={box} className="absolute inset-0" style={{ visibility: drawn ? 'visible' : 'hidden' }} />
    </div>
  );
}
