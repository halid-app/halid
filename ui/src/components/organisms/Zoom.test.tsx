// Edit's zoom and pan, the before view and the clipping warnings by
// keyboard (NFR-KEY-01; FR-VIEW-01, -03, -04), on the rendered app and the
// mock backend (the real core, as WebAssembly).
import { act, fireEvent } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { backend } from '../../backend';
import { useData } from '../../store/data';
import { frame, openEdit, press, s, settle } from '../../test/edit';

const readout = () => document.querySelector('[data-component="ZoomControl"] span')?.textContent;
const navigator = () => document.querySelector('[data-component="ZoomNavigator"]');
const loadText = () => document.querySelector('[data-component="ZoomControl"] span:last-child')?.textContent;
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

/** The detail preview has loaded, this many pixels wide. */
async function detailLoaded(width: number) {
  const img = document.querySelector<HTMLImageElement>(
    '[data-component="LightTable"] [data-component="Frame"] img:last-of-type',
  );
  Object.defineProperty(img!, 'naturalWidth', { value: width, configurable: true });
  fireEvent.load(img!);
  await settle();
}

describe('zoom', () => {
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
    expect(region).toHaveBeenCalled();
    const [, rev, rect, scale, before] = region.mock.calls.at(-1)!;
    expect([rev, scale, before]).toEqual([frame().rev, 1, null]);
    expect(rect.w * output()[0]).toBeCloseTo(512);
    expect(loadText()).toMatch(/^DETAIL 0%$/);
    // Every tile in: the frame at full resolution.
    for (const img of document.querySelectorAll('[data-role="full-res"] img')) fireEvent.load(img);
    await settle();
    expect(loadText()).toBe('FULL RESOLUTION');
    // 25%: the detail has fewer than twice the pixels it needs, so tiles still, at 25%.
    await press('Ctrl+Minus');
    await press('Ctrl+Minus');
    expect(s().zoom).toBe(0.25);
    expect(region.mock.calls.at(-1)![3]).toBe(0.25);
    // A detail with twice them is sharp enough: no tiles.
    await detailLoaded(Math.round(output()[0] * 0.6));
    region.mockClear();
    await press('Alt+ArrowRight');
    expect(region).not.toHaveBeenCalled();
    region.mockRestore();
  });

  // A preview with more pixels than fit shows, or fewer (a 20 MP frame's is a quarter of it).
  it.each([1.5, 0.5])(
    'fit is sharp too, the preview at %s× fit: tiles once the frame settles; a step shows the preview at once, then they come back',
    async (k) => {
      const region = vi.spyOn(backend().previews, 'region');
      await openEdit('Lab');
      expect(s().zoom).toBe('fit');
      const fit = Number(/FIT · (\d+)%/.exec(readout() ?? '')![1]) / 100;
      await detailLoaded(Math.round(output()[0] * fit * k));
      await act(() => new Promise((r) => setTimeout(r, 200)));
      const tilesNow = () => document.querySelectorAll('[data-role="full-res"]').length;
      expect(tilesNow()).toBeGreaterThan(0);
      expect(region.mock.calls.at(-1)![1]).toBe(frame().rev);
      // A step: the old tiles go, so the preview's new correction shows, and no badge.
      await press('KeyW');
      expect(tilesNow()).toBe(0);
      expect(loadText()).toBe('');
      // Settled: tiles of the new revision.
      await act(() => new Promise((r) => setTimeout(r, 200)));
      expect(tilesNow()).toBeGreaterThan(0);
      expect(region.mock.calls.at(-1)![1]).toBe(frame().rev);
      region.mockRestore();
    },
  );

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
