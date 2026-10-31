// SPEC §9.1: each tile subscribes to its own frame, so a keypress re-renders
// only the tile of the frame it changed (NFR-PERF-01).
import { render } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { backend } from '../../backend';
import type { FrameId } from '../../backend/contract.gen';
import { onKeyDown } from '../../keys/dispatcher';
import { useApp } from '../../store/app';
import { ReviewGrid } from './ReviewGrid';

/** Which frames' components rendered: everything that draws a frame subscribes through `useFrame`. */
const renders: FrameId[] = [];
vi.mock('../../store/hooks', async (importOriginal) => {
  const hooks = await importOriginal<typeof import('../../store/hooks')>();
  return {
    ...hooks,
    useFrame: (id: FrameId | undefined) => {
      if (id) renders.push(id);
      return hooks.useFrame(id);
    },
  };
});

const settle = async () => {
  await backend().idle();
  await new Promise((r) => setTimeout(r, 0));
};

describe('Review tiles', () => {
  it('a keypress re-renders only the frame it changed', async () => {
    await useApp.getState().openScan('cs', 15);
    render(<ReviewGrid />);
    expect(new Set(renders).size).toBe(36);

    renders.length = 0;
    onKeyDown(new KeyboardEvent('keydown', { key: 'Enter', code: 'Enter' }));
    await settle();
    // Frame 16's tile, edge print and caption, and again when its render arrived.
    expect(renders.length).toBeGreaterThan(0);
    expect(new Set(renders)).toEqual(new Set(['f016']));
  });

  it('moving the cursor re-renders only the frames it leaves and reaches', async () => {
    await useApp.getState().openScan('cs', 15);
    render(<ReviewGrid />);
    renders.length = 0;
    onKeyDown(new KeyboardEvent('keydown', { key: 'ArrowRight', code: 'ArrowRight' }));
    await settle();
    expect(new Set(renders)).toEqual(new Set(['f016', 'f017']));
  });

  it('a frame turned to portrait shows whole, as tall as the others, in the middle of its place', async () => {
    await useApp.getState().openScan('cs', 15);
    await useApp.getState().control('rotate', { type: 'set', value: '90' });
    await settle();
    const { container } = render(<ReviewGrid />);
    const places = [...container.querySelectorAll<HTMLElement>('[data-component="StripFrame"]')];
    const box = (i: number) => {
      const { left, top, width, height } = places[i].querySelector<HTMLElement>('[data-component="Frame"]')!.style;
      return [left, top, width, height].map(parseFloat);
    };
    // Every frame's place on the strip is the same; a frame left as it is fills it.
    expect(places[15].style.width).toBe(places[14].style.width);
    expect(places[15].style.height).toBe(places[14].style.height);
    expect(box(14)).toEqual([0, 0, 100, 100]);
    // The turned one is its full height and four ninths of its width (2:3 in 3:2), the film either side.
    const [left, top, width, height] = box(15);
    expect([top, height]).toEqual([0, 100]);
    expect(width).toBeCloseTo(44.4, 0);
    expect(left).toBeCloseTo((100 - width) / 2);
  });
});
