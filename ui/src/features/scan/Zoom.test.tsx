// Edit's zoom and pan, the before view and the clipping warnings by keyboard (NFR-KEY-01).
import { act, fireEvent } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { backend } from '../../backend';
import { useData } from '../../store/data';
import { frame, openEdit, press, s, settle } from '../../test/edit';

const readout = () => document.querySelector('[data-component="ZoomControl"] [data-part="zoom"]')?.textContent;
const navigator = () => document.querySelector('[data-component="ZoomNavigator"]');
const loadText = () => document.querySelector('[data-part="zoom-load"]')?.textContent ?? '';
const output = () => frame().layout!.outputSize;

/** Hold a key down (no key up), as `\` is held. */
const hold = (code: string, key: string) =>
  act(async () => {
    (document.activeElement ?? document.body).dispatchEvent(
      new KeyboardEvent('keydown', { key, code, bubbles: true, cancelable: true }),
    );
  });
const release = (code: string, key: string) =>
  act(async () => {
    (document.activeElement ?? document.body).dispatchEvent(
      new KeyboardEvent('keyup', { key, code, bubbles: true, cancelable: true }),
    );
  });

/** A zoom has settled: tiles take its scale once it has (a pinch would ask for each step's). */
const zoomSettled = () => act(() => new Promise((r) => setTimeout(r, 200)));

/** Full-resolution tiles on show, by their images' addresses. */
const shownTiles = () =>
  [...document.querySelectorAll<HTMLImageElement>('[data-role="full-res"] img')].map((im) => im.src);

/** The tiles still loading have come; all but `left` of them. */
async function tilesLoaded(left = 0) {
  const loading = [...document.querySelectorAll<HTMLImageElement>('[data-role="full-res-loading"] img')];
  // In one go, as a browser can: each has to count, though they render together.
  act(() => loading.slice(0, loading.length - left).forEach((img) => fireEvent.load(img)));
  await settle();
}

/** The detail preview has loaded, this many pixels wide. */
async function detailLoaded(width: number) {
  const img = document.querySelector<HTMLImageElement>(
    '[data-component="LightTable"] [data-component="Frame"] img:last-of-type',
  );
  Object.defineProperty(img!, 'naturalWidth', { value: width, configurable: true });
  // In the output's shape, or the format's while the core doesn't know it.
  const [w, h] = frame().layout?.outputSize ?? [3, 2];
  Object.defineProperty(img!, 'naturalHeight', { value: Math.round((width * h) / w), configurable: true });
  fireEvent.load(img!);
  await settle();
}

describe('zoom', () => {
  it('has its control in the frame panel, and on the frame’s line with the sidebar hidden', async () => {
    await openEdit('Lab');
    expect(document.querySelector('[data-component="SidebarFrame"] [data-component="ZoomControl"]')).not.toBeNull();
    // The zoom itself goes to 100% from fit, and back, as a double click on the frame does.
    const zoom = () => document.querySelector<HTMLButtonElement>('[data-component="ZoomControl"] [data-part="zoom"]')!;
    act(() => zoom().click());
    expect(s().zoom).toBe(1);
    act(() => zoom().click());
    expect(s().zoom).toBe('fit');
    await press('Ctrl+KeyB');
    expect(document.querySelector('[data-component="FrameLine"] [data-component="ZoomControl"]')).not.toBeNull();
    // Shown again: the window remembers it for the tests after.
    await press('Ctrl+KeyB');
  });

  it('Ctrl = and Ctrl − step through 25–400% and back to fit; Ctrl 1 is 100%, Ctrl 0 fits', async () => {
    await openEdit('Lab');
    expect(s().zoom).toBe('fit');
    expect(readout()).toMatch(/^FIT · \d+%$/);
    expect(navigator()).toBeNull();
    const seen: unknown[] = [];
    for (let i = 0; i < 6; i++) {
      await press('Ctrl+Equal');
      seen.push(s().zoom);
    }
    expect(seen).toEqual([0.25, 0.5, 1, 2, 4, 4]);
    expect(readout()).toBe('400%');
    expect(navigator()).not.toBeNull();
    for (let i = 0; i < 5; i++) await press('Ctrl+Minus');
    expect(s().zoom).toBe('fit');
    await press('Ctrl+Digit1');
    expect(s().zoom).toBe(1);
    expect(readout()).toBe('100%');
    await press('Ctrl+Digit0');
    expect(s().zoom).toBe('fit');
  });

  it('Alt+arrows pan when zoomed (⇧ further), and keep the view on the frame', async () => {
    await openEdit('Lab');
    await press('Alt+ArrowRight');
    expect(s().toastMsg).toBe('Zoom in first — Ctrl = or Ctrl 1');
    await press('Ctrl+Digit1');
    expect(s().centre).toEqual([0.5, 0.5]);
    await press('Alt+ArrowRight');
    expect(s().centre[0]).toBeCloseTo(0.5 + 120 / output()[0]);
    await press('Alt+Shift+ArrowUp');
    expect(s().centre[1]).toBeCloseTo(0.5 - 400 / output()[1]);
    for (let i = 0; i < 20; i++) await press('Alt+Shift+ArrowLeft');
    const view = document.querySelector<HTMLElement>('[data-component="ZoomNavigator"] > div:last-child')!;
    // At the frame's left edge, not past it.
    expect(view.style.left).toBe('0%');
  });

  it('renders full-resolution tiles once the screen shows more than the detail has', async () => {
    const region = vi.spyOn(backend().previews, 'region');
    await openEdit('Lab');
    await press('Ctrl+Digit1');
    await detailLoaded(Math.round(output()[0] * 0.43));
    await zoomSettled();
    expect(region).toHaveBeenCalled();
    const [, rev, rect, px, before] = region.mock.calls.at(-1)!;
    expect([rev, before]).toEqual([frame().rev, null]);
    expect(rect.w * output()[0]).toBeCloseTo(512);
    // At 100%, a tile's own pixels: 512 across, one to one with the screen.
    expect(px.w).toBe(512);
    expect(loadText()).toMatch(/^DETAIL 0%$/);
    // Every tile in: the frame at full resolution.
    await tilesLoaded();
    await settle();
    expect(loadText()).toBe('FULL RESOLUTION');
    // 25%: the detail has fewer than twice the pixels it needs, so tiles still, at 25%.
    await press('Ctrl+Minus');
    await press('Ctrl+Minus');
    expect(s().zoom).toBe(0.25);
    await zoomSettled();
    // At 25%, a quarter of its full-resolution pixels: the screen's.
    const [, , quarter, shown] = region.mock.calls.at(-1)!;
    expect(Math.abs(shown.w - quarter.w * output()[0] * 0.25)).toBeLessThanOrEqual(1);
    expect(Math.abs(shown.h - quarter.h * output()[1] * 0.25)).toBeLessThanOrEqual(1);
    // A detail with twice them is sharp enough: no tiles.
    await detailLoaded(Math.round(output()[0] * 0.6));
    region.mockClear();
    await press('Alt+ArrowRight');
    expect(region).not.toHaveBeenCalled();
    region.mockRestore();
  });

  it('zoomed in short of the preview: a whole set of tiles once the frame settles, never tile by tile', async () => {
    const region = vi.spyOn(backend().previews, 'region');
    await openEdit('Lab');
    await press('Ctrl+Equal');
    expect(s().zoom).toBe(0.25);
    // Fewer than twice the pixels 25% shows, more than it shows: tiles, once settled.
    await detailLoaded(Math.round(output()[0] * 0.43));
    await zoomSettled();
    expect(region.mock.calls.at(-1)![1]).toBe(frame().rev);
    // All but one in: none shows yet. The last: all of them.
    await tilesLoaded(1);
    expect(shownTiles()).toEqual([]);
    await tilesLoaded();
    const first = shownTiles();
    expect(first.length).toBeGreaterThan(0);
    // A step: the whole set on show stays, and no badge, until the next whole set has come.
    await press('KeyW');
    expect(shownTiles()).toEqual(first);
    expect(loadText()).toBe('');
    // Settled: the next set is asked for at the new revision. (The mock's tiles are one photo, so they're in at once.)
    await act(() => new Promise((r) => setTimeout(r, 200)));
    expect(region.mock.calls.at(-1)![1]).toBe(frame().rev);
    await tilesLoaded();
    expect(shownTiles()).toHaveLength(first.length);
    region.mockRestore();
  });

  // A preview with more pixels than fit shows, or fewer (a 20 MP frame's is a quarter of it).
  it.each([1.5, 0.5])(
    'fit on the CPU, the preview at %s× fit: the frame at its own size once it settles, then at each correction, the picture on show staying until it comes (#317)',
    async (k) => {
      const region = vi.spyOn(backend().previews, 'region');
      const frames = vi.spyOn(backend().previews, 'frame');
      // The revisions the frame on show was asked for at: at its own size, or its detail.
      const asked = (own: boolean) =>
        frames.mock.calls
          .filter(([ref, , , , view]) => ref.frame === frame().id && (view ?? 'final') === 'final')
          .filter(([, , size]) => (own ? typeof size !== 'string' : size === 'detail'))
          .map(([, rev, size, before]) => ({ rev, size, before }));
      const picture = () => document.querySelector<HTMLImageElement>('[data-role^="own-size"] img');
      await openEdit('Lab');
      expect(s().zoom).toBe('fit');
      const fit = Number(/FIT · (\d+)%/.exec(readout() ?? '')![1]) / 100;
      await detailLoaded(Math.round(output()[0] * fit * k));
      await act(() => new Promise((r) => setTimeout(r, 200)));
      // Settled: at the device pixels its box covers.
      const box = document.querySelector<HTMLElement>('[data-component="ZoomedFrame"] > div')!;
      const first = asked(true).at(-1)!;
      expect(first.rev).toBe(frame().rev);
      expect(first.size).toEqual({
        w: Math.round(parseFloat(box.style.width) * devicePixelRatio),
        h: Math.round(parseFloat(box.style.height) * devicePixelRatio),
      });
      const img = picture()!;
      act(() => void fireEvent.load(img));
      await settle();
      // A correction: asked for at once, in the same picture; the detail under it isn't asked for again.
      const detail = asked(false).at(-1)!.rev;
      await press('KeyW');
      expect(asked(true).at(-1)!.rev).toBe(frame().rev);
      expect(picture()).toBe(img);
      expect(asked(false).at(-1)!.rev).toBe(detail);
      // Held `\`: the before at its own size, asked for at once, in a picture of its own, over its detail.
      await hold('Backslash', '\\');
      expect(asked(true).at(-1)).toMatchObject({ rev: frame().rev, before: 'auto' });
      expect(picture()).not.toBe(img);
      expect(asked(false).at(-1)).toMatchObject({ rev: frame().rev, before: 'auto' });
      await release('Backslash', '\\');
      // Never tiled: the whole frame is on screen.
      expect(region).not.toHaveBeenCalled();
      region.mockRestore();
      frames.mockRestore();
    },
  );

  it('fit on the CPU: once the frame is on show at its own size, the next is fetched at the size the step asks for (#333)', async () => {
    const ahead = vi.spyOn(backend().previews, 'ahead');
    const frames = vi.spyOn(backend().previews, 'frame');
    const picture = () => document.querySelector<HTMLImageElement>('[data-role^="own-size"] img');
    await openEdit('Lab');
    const fit = Number(/FIT · (\d+)%/.exec(readout() ?? '')![1]) / 100;
    await detailLoaded(Math.round(output()[0] * fit * 0.5));
    await act(() => new Promise((r) => setTimeout(r, 200)));
    // Asked for, not on show yet: the next frame isn't fetched in its way.
    expect(picture()).not.toBeNull();
    expect(ahead).not.toHaveBeenCalled();
    act(() => void fireEvent.load(picture()!));
    await settle();
    const next = useData.getState().open!.frameIds[s().active + 1];
    expect(ahead).toHaveBeenCalledTimes(1);
    const [ref, rev, px] = ahead.mock.calls[0];
    expect([ref.frame, rev]).toEqual([next, useData.getState().frames[next]!.rev]);
    // The step asks for it at that size: the engine kept it.
    frames.mockClear();
    await press('ArrowRight');
    expect(frame().id).toBe(next);
    const own = frames.mock.calls.filter(([r, , size]) => r.frame === next && typeof size !== 'string');
    expect(own.map(([, , size]) => size)).toContainEqual(px);
    ahead.mockRestore();
    frames.mockRestore();
  });

  it('a quarter turn keeps the frame’s shape until the turned picture is on show: never stretched', async () => {
    await openEdit('Frame');
    await detailLoaded(Math.round(output()[0] * 0.25));
    const box = () => {
      const el = document.querySelector<HTMLElement>('[data-component="ZoomedFrame"] > div')!;
      return parseFloat(el.style.width) / parseFloat(el.style.height);
    };
    const landscape = box();
    expect(landscape).toBeGreaterThan(1);
    await press('BracketRight');
    // The core says portrait now; the picture on show is still the landscape one.
    expect(output()[0]).toBeLessThan(output()[1]);
    expect(box()).toBeCloseTo(landscape, 3);
    // The turned picture loads: portrait.
    await detailLoaded(Math.round(output()[0] * 0.25));
    expect(box()).toBeLessThan(1);
  });

  it('a double click zooms to 100% where it is, and back to fit', async () => {
    await openEdit('Lab');
    const el = document.querySelector('[data-component="ZoomedFrame"]')!;
    // Right of the middle: the view's centre follows the frame's point there.
    fireEvent.doubleClick(el, { clientX: 700, clientY: 300 });
    await settle();
    expect(s().zoom).toBe(1);
    expect(s().centre[0]).toBeGreaterThan(0.5);
    fireEvent.doubleClick(el, { clientX: 700, clientY: 300 });
    await settle();
    expect(s().zoom).toBe('fit');
  });

  it('a pinch zooms about its point, as WebKit sends it or as a Ctrl wheel; two fingers pan; the page never zooms', async () => {
    await openEdit('Lab');
    const el = document.querySelector('[data-component="ZoomedFrame"]')!;
    const fit = Number(/FIT · (\d+)%/.exec(readout() ?? '')![1]) / 100;
    // WebKit's gesture events, the scale since the gesture began.
    const gesture = (type: string, scale: number) => {
      const e = Object.assign(new Event(type, { cancelable: true }), { scale, clientX: 500, clientY: 300 });
      el.dispatchEvent(e);
      return e.defaultPrevented;
    };
    expect(gesture('gesturestart', 1)).toBe(true);
    gesture('gesturechange', 1.5);
    await settle();
    const half = s().zoom as number;
    expect(half).toBeCloseTo(fit * 1.5, 1);
    gesture('gesturechange', 2);
    expect(gesture('gestureend', 2)).toBe(true);
    await settle();
    // Each change scales by its own step: 2 after 1.5 is another 4/3.
    expect((s().zoom as number) / half).toBeCloseTo(4 / 3, 6);
    // A Ctrl wheel (Chromium's pinch), in: and the page isn't zoomed.
    const before = s().zoom as number;
    expect(fireEvent.wheel(el, { ctrlKey: true, deltaY: -40, clientX: 500, clientY: 300 })).toBe(false);
    await settle();
    expect(s().zoom as number).toBeCloseTo(before * Math.exp(0.4), 3);
    // Two fingers pan when zoomed.
    const centre = s().centre;
    expect(fireEvent.wheel(el, { deltaX: 120, deltaY: 0 })).toBe(false);
    await settle();
    expect(s().centre[0]).toBeGreaterThan(centre[0]);
    // Out past fit is fit; there, two fingers do nothing and aren't held back.
    fireEvent.wheel(el, { ctrlKey: true, deltaY: 50 });
    fireEvent.wheel(el, { ctrlKey: true, deltaY: 50 });
    fireEvent.wheel(el, { ctrlKey: true, deltaY: 50 });
    await settle();
    expect(s().zoom).toBe('fit');
    expect(fireEvent.wheel(el, { deltaX: 120, deltaY: 0 })).toBe(true);
  });

  it('in Pick neutral a pinch zooms, as Ctrl = does; a double click leaves the zoom to the keys', async () => {
    await openEdit('Lab');
    await act(async () => s().startMode('neutral'));
    await settle();
    const el = document.querySelector('[data-component="ZoomedFrame"]')!;
    fireEvent.doubleClick(el, { clientX: 500, clientY: 300 });
    await settle();
    expect(s().zoom).toBe('fit');
    expect(fireEvent.wheel(el, { ctrlKey: true, deltaY: -40, clientX: 500, clientY: 300 })).toBe(false);
    await settle();
    expect(typeof s().zoom).toBe('number');
  });

  it('fits until the frame’s size is known, then zooms as sharp as the detail is', async () => {
    const region = vi.spyOn(backend().previews, 'region');
    await openEdit('Lab');
    const { id, layout } = frame();
    const setLayout = (l: typeof layout) =>
      act(async () => useData.setState((d) => ({ frames: { ...d.frames, [id]: { ...d.frames[id], layout: l } } })));
    await setLayout(null);
    expect(readout()).toBe('FIT');
    // The detail loads before the core knows the frame's size.
    await detailLoaded(Math.round(layout!.outputSize[0] * 0.43));
    await press('Ctrl+Digit1');
    expect(region).not.toHaveBeenCalled();
    await setLayout(layout);
    expect(readout()).toBe('100%');
    await zoomSettled();
    expect(region).toHaveBeenCalled();
    region.mockRestore();
  });

  it('a mode opens fitted; Pick neutral zooms with Ctrl = −', async () => {
    await openEdit('Lab');
    await press('Ctrl+Digit1');
    await press('KeyC');
    expect(s().mode).toMatchObject({ kind: 'crop' });
    expect(s().zoom).toBe('fit');
    await press('Escape');
    await act(async () => s().startMode('neutral'));
    await settle();
    await press('Ctrl+Equal');
    expect(s().zoom).toBe(0.25);
    // Moving the patch keeps the zoom.
    await press('ArrowRight');
    expect(s().zoom).toBe(0.25);
  });
});

describe('before and after', () => {
  it('held \\ shows the auto result, or the plain inversion as Preferences says, with its badge', async () => {
    const frameOf = vi.spyOn(backend().previews, 'frame');
    await openEdit('Lab');
    await hold('Backslash', '\\');
    expect(document.querySelector('[data-component="LightTable"]')?.textContent).toContain('BEFORE · AUTO');
    expect(frameOf.mock.calls.at(-1)?.[3]).toBe('auto');
    await release('Backslash', '\\');
    expect(document.querySelector('[data-component="LightTable"]')?.textContent).not.toContain('BEFORE');
    await act(() => s().setPreference('beforeShows', { type: 'set', value: 'uncorrected' }));
    await settle();
    expect(useData.getState().preferences?.before).toBe('uncorrected');
    await hold('Backslash', '\\');
    expect(document.querySelector('[data-component="LightTable"]')?.textContent).toContain('BEFORE · UNCORRECTED');
    expect(frameOf.mock.calls.at(-1)?.[3]).toBe('uncorrected');
    await release('Backslash', '\\');
    frameOf.mockRestore();
  });
});

describe('clipping warnings', () => {
  it('P lays stripes and dots over the frame, says what they mean, and hides while \\ is held', async () => {
    await openEdit('Levels', 21);
    expect(document.querySelector('[data-component="ClipOverlay"]')).toBeNull();
    await press('KeyP');
    const kinds = [...document.querySelectorAll<HTMLElement>('[data-component="ClipOverlay"]')].map(
      (e) => e.dataset.kind,
    );
    expect(kinds).toEqual(['highlights', 'shadows']);
    const legend = document.querySelector('[data-component="ClipLegend"]')?.textContent;
    expect(legend).toMatch(/^Stripes: highlights clipped \d+\.\d%Dots: shadows clipped \d+\.\d%$/);
    await hold('Backslash', '\\');
    expect(document.querySelector('[data-component="ClipOverlay"]')).toBeNull();
    await release('Backslash', '\\');
    await press('KeyP');
    expect(document.querySelector('[data-component="ClipLegend"]')).toBeNull();
  });
});
