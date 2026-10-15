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
    const tiles = [...container.querySelectorAll<HTMLElement>('[data-component="ReviewTile"]')];
    const size = (el: HTMLElement) => [parseFloat(el.style.width), parseFloat(el.style.height)];
    const picture = (i: number) => tiles[i].querySelector<HTMLElement>('[data-component="Frame"]')!;
    const [w, h] = size(tiles[15]);
    // Its place on the strip is every frame's; a frame left as it is fills it.
    expect(size(tiles[14])).toEqual([w, h]);
    expect(size(picture(14))).toEqual([w, h]);
    // The turned one is the format's height, two thirds of it wide, and the film shows either side.
    expect(size(picture(15))).toEqual([Math.round((h * 2) / 3), h]);
    expect(tiles[15].className).toContain('justify-center');
  });
});
