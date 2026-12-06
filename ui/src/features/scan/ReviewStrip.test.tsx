// Each tile subscribes to its own frame, so a keypress re-renders only that tile (NFR-PERF-01).
import { act, fireEvent, render } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { backend } from '../../backend';
import type { FrameId } from '../../backend/contract.gen';
import { keyLabel } from '../../keys/describe';
import { onKeyDown } from '../../keys/dispatcher';
import { useApp } from '../../store/app';
import { applyBatch, useData } from '../../store/data';
import { stopIfLate } from '../../test/late';
import { ReviewFocus } from './ReviewFocus';
import { ReviewGrid } from './ReviewGrid';
import { ScanHeader } from './ScanHeader';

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
  stopIfLate();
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

  it('a skipped frame keeps its brightness: its edge print strikes its number out and says SKIPPED', async () => {
    await useApp.getState().openScan('cs', 15);
    render(<ReviewGrid />);
    // CineStill's frame 3 is skipped.
    const edges = [...document.querySelectorAll('[data-component="EdgePrint"] > div')];
    expect(edges[2].textContent).toMatch(/^3.*SKIPPED$/);
    expect(edges[1].textContent).toMatch(/2A$/);
    expect([...document.querySelectorAll('[data-component="EdgePrint"] s')].map((e) => e.textContent)).toEqual(['3']);
    expect([...document.querySelectorAll('img')].filter((i) => i.style.opacity)).toEqual([]);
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
    // In percent of the place, whatever unit it's set in.
    const box = (i: number) => {
      const { left, top, width, height } = places[i].querySelector<HTMLElement>('[data-component="Frame"]')!.style;
      const place = [parseFloat(places[i].style.width), parseFloat(places[i].style.height)];
      return [left, top, width, height].map((v, j) =>
        v.endsWith('px') ? (parseFloat(v) / place[j % 2]) * 100 : parseFloat(v),
      );
    };
    // Every frame's place on the strip is the same; a frame left as it is fills it.
    expect(places[15].style.width).toBe(places[14].style.width);
    expect(places[15].style.height).toBe(places[14].style.height);
    expect(box(14)).toEqual([0, 0, 100, 100]);
    // The turned one is its full height and four ninths of its width (2:3 in 3:2), to a whole pixel.
    const [left, top, width, height] = box(15);
    const pixel = 100 / parseFloat(places[15].style.width);
    expect([top, height]).toEqual([0, 100]);
    expect(Math.abs(width - 44.4)).toBeLessThan(pixel);
    expect(Math.abs(left - (100 - width) / 2)).toBeLessThan(pixel);
  });

  it('a frame not rendered yet shows the camera’s preview as the scan turns its captures (FR-GEO-03, -12)', async () => {
    await useApp.getState().openScan('cs', 15);
    await settle();
    // An upside-down scan from a mirrored setup, frame 1 not rendered yet.
    useData.setState((d) => ({
      open: {
        ...d.open!,
        scan: { ...d.open!.scan, upsideDown: true, setup: { ...d.open!.scan.setup!, mirrored: true } },
      },
      frames: { ...d.frames, f001: { ...d.frames.f001, stats: null } },
    }));
    const { container } = render(<ReviewGrid />);
    const under = (i: number) =>
      container.querySelectorAll('[data-component="StripFrame"]')[i].querySelector('img')!.classList;
    expect(['rotate-180', '-scale-x-100'].every((c) => under(0).contains(c))).toBe(true);
    // Rendered, the tile under it already comes turned.
    expect(['rotate-180', '-scale-x-100'].some((c) => under(1).contains(c))).toBe(false);
  });

  it('in the Strip layout, asks for the next strip at its own size ahead of time', async () => {
    window.devicePixelRatio = 2;
    const frame = vi.spyOn(backend().previews, 'frame');
    try {
      await useApp.getState().openScan('cs', 15);
      useApp.setState({ reviewMode: 'strip' });
      await settle();
      const { container } = render(<ReviewFocus />);
      const place = container.querySelector<HTMLElement>('[data-component="StripFrame"]')!.style;
      // Frames 16–18 on show (from frame 16, three to a strip), so 19–21 ahead, at the size their pictures will have.
      const ahead = frame.mock.calls
        .filter(([ref, , size]) => typeof size === 'object' && ref.index > 18)
        .map(([ref, , size]) => [ref.index, size]);
      const px = { w: parseFloat(place.width) * 2, h: parseFloat(place.height) * 2 };
      expect(ahead).toEqual([
        [19, px],
        [20, px],
        [21, px],
      ]);
    } finally {
      frame.mockRestore();
      window.devicePixelRatio = 1;
      useApp.setState({ reviewMode: 'grid' });
    }
  });

  it('asks for each frame at the device pixels its picture covers, over its tile', async () => {
    window.devicePixelRatio = 2;
    const frame = vi.spyOn(backend().previews, 'frame');
    try {
      await useApp.getState().openScan('cs', 15);
      await useApp.getState().control('rotate', { type: 'set', value: '90' });
      await settle();
      const { container } = render(<ReviewGrid />);
      const places = [...container.querySelectorAll<HTMLElement>('[data-component="StripFrame"]')];
      const asked = (id: string) =>
        frame.mock.calls.filter(([ref, , size]) => ref.frame === id && typeof size === 'object').at(-1)?.[2];
      for (const [i, id] of [
        [14, 'f015'],
        [15, 'f016'],
      ] as const) {
        const picture = places[i].querySelector<HTMLElement>('[data-component="Frame"]')!.style;
        expect(asked(id), id).toEqual({ w: parseFloat(picture.width) * 2, h: parseFloat(picture.height) * 2 });
      }
    } finally {
      frame.mockRestore();
      window.devicePixelRatio = 1;
    }
  });

  it('asks again for a picture that wasn’t there when the frame’s render lands (#389)', async () => {
    await useApp.getState().openScan('cs', 15);
    await settle();
    const { container } = render(<ReviewGrid />);
    const shown = () => container.querySelectorAll('[data-component="StripFrame"]')[15].querySelectorAll('img');
    const own = [...shown()].at(-1)!;
    fireEvent.error(own);
    const f = useData.getState().frames.f016;
    act(() =>
      applyBatch({
        seq: 1000,
        events: [{ type: 'frameRendered', frame: 'f016', rev: f.rev, stats: { ...f.stats! }, verdict: f.verdict! }],
      }),
    );
    const again = [...shown()].at(-1)!;
    expect(again).not.toBe(own);
    expect(again.getAttribute('src')).toBe(own.getAttribute('src'));
  });
});

describe('Review’s clicks run commands', () => {
  it('a tile’s double-click edits it, and its tip names the key that does', async () => {
    await useApp.getState().openScan('cs', 15);
    const { container } = render(<ReviewGrid />);
    const tile = container.querySelectorAll<HTMLElement>('[data-component="StripFrame"]')[3];
    expect(tile.title).toBe(`Double-click or ${keyLabel('view.toggleEdit', ['scan'])} to edit`);
    await act(async () => void fireEvent.doubleClick(tile));
    expect([useApp.getState().screen, useApp.getState().active]).toEqual(['detail', 3]);
  });

  it('the header’s menus: a layout, a surround and the view chosen from each', async () => {
    await useApp.getState().openScan('cs', 15);
    const { container } = render(<ScanHeader />);
    const choose = (part: string, value: string) =>
      fireEvent.change(container.querySelector(`[data-part="${part}"] select`)!, { target: { value } });
    await act(async () => void choose('layout', 'strip'));
    await act(async () => void choose('surround', 'mid'));
    await act(async () => void choose('view', 'detail'));
    const { reviewMode, surroundReview, screen } = useApp.getState();
    expect([reviewMode, surroundReview, screen]).toEqual(['strip', 'mid', 'detail']);
  });
});
