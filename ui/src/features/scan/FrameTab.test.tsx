// The Frame tab, crop mode and the frame's corners by keyboard alone (NFR-KEY-01).
import { act, fireEvent, render } from '@testing-library/react';
import { describe, expect, it, onTestFinished, vi } from 'vitest';
import { backend } from '../../backend';
import type { Crop } from '../../backend/contract.gen';
import { App } from '../../App';
import { runCommand } from '../../commands';
import { aspectOf, MOVED } from '../../domain/crop';
import type { Quad } from '../../domain/region';
import type { CornersMode, CropMode } from '../../store/mode';
import { keyLabel } from '../../keys/describe';
import { SETTLE_MS } from '../../lib/settled';
import { useApp } from '../../store/app';
import { d, focusControl, frame, holdClock, openEdit, press, s, settle } from '../../test/edit';

const cropMode = () => s().mode as CropMode;
const cornersMode = () => s().mode as CornersMode;
const layout = () => frame().layout!;

/** Two quads within a pixel of a 6000 × 4000 capture's. */
const sameQuad = (a: Quad, b: Quad) => expect(a.flat().every((v, i) => Math.abs(v - b.flat()[i]) < 1e-4)).toBe(true);

/** The clock held, so a press, however slow, never outlasts the settle time (#604); the returned step lets it pass. */
function holdSettle() {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  return () => act(() => vi.advanceTimersByTimeAsync(SETTLE_MS));
}

const close = (a: Crop, b: Crop) =>
  expect([a.x, a.y, a.w, a.h].map((v, i) => v - [b.x, b.y, b.w, b.h][i]).every((v) => Math.abs(v) < 1e-4)).toBe(true);

describe('crop mode', () => {
  it('C opens it on the crop; the keys move and size the box, which keeps its shape; ↵ is one change', async () => {
    await openEdit('Frame');
    await press('KeyC');
    expect(s().mode).toMatchObject({ kind: 'crop' });
    expect(document.querySelector('[data-component="CropOverlay"]')).not.toBeNull();
    const start = layout().crop;
    close(cropMode().draft, start);
    const size = layout().frameSize;
    const shape = aspectOf(start, size);
    // Pull the right edge in, then move the box left: still 3:2.
    for (let i = 0; i < 4; i++) await press('Alt+Shift+ArrowRight');
    await press('Shift+ArrowLeft');
    const box = cropMode().draft;
    expect(box.w).toBeLessThan(start.w);
    expect(aspectOf(box, size)).toBeCloseTo(shape, 3);
    expect(document.querySelector('[data-component="CropReadout"]')?.textContent).toMatch(
      /px · 3:2 landscape · ±0\.0°$/,
    );
    // Nothing changes until ↵, which never accepts the frame.
    expect(frame().edit.geometry.crop).toBeNull();
    await press('Enter');
    expect(s().mode).toBeNull();
    close(layout().crop, box);
    expect(frame().edit.state).not.toBe('accepted');
    // One change: one undo.
    await press('Ctrl+KeyZ');
    expect(frame().edit.geometry.crop).toBeNull();
  });

  it('the box keeps its size at the picture’s edge: moved, it stops there; an edge pushed, the opposite one stays', async () => {
    await openEdit('Frame');
    await press('KeyC');
    for (let i = 0; i < 6; i++) await press('Alt+Shift+ArrowRight');
    const small = cropMode().draft;
    // Moved right, well past the edge: the same size, stopped at it.
    for (let i = 0; i < 12; i++) await press('Shift+ArrowRight');
    const moved = cropMode().draft;
    expect([moved.w, moved.h].map((v, i) => v - [small.w, small.h][i]).every((v) => Math.abs(v) < 1e-4)).toBe(true);
    expect(moved.x + moved.w).toBeCloseTo(1, 4);
    // The right edge pushed out there: nothing moves.
    await press('Alt+ArrowRight');
    close(cropMode().draft, moved);
    // The left edge pushed out: the right edge stays, the box grows.
    for (let i = 0; i < 3; i++) await press('Alt+ArrowLeft');
    const grown = cropMode().draft;
    expect(grown.w).toBeGreaterThan(moved.w);
    expect(grown.x + grown.w).toBeCloseTo(1, 4);
  });

  it('the box only ever shows as the frame keeps it: never past the picture’s edge, even for a moment', async () => {
    await openEdit('Frame');
    await press('KeyC');
    for (let i = 0; i < 6; i++) await press('Alt+Shift+ArrowRight');
    const small = cropMode().draft;
    // Dragged far past the right edge: what the hand did isn't drawn, only what comes back fitted.
    s().setCropDraft({ ...small, x: small.x + 0.5 }, MOVED);
    expect(cropMode().draft).toBe(small);
    await settle();
    const fitted = cropMode().draft;
    expect(fitted.w).toBeCloseTo(small.w, 4);
    expect(fitted.x + fitted.w).toBeCloseTo(1, 4);
  });

  it('an edge pushed out grows the box from the opposite side, sliding along it to reach the picture’s edge', async () => {
    await openEdit('Frame');
    await press('KeyC');
    const start = layout().crop;
    for (let i = 0; i < 6; i++) await press('Alt+Shift+ArrowRight');
    // Up against the top: growing about its middle, it couldn't grow at all.
    await press('Shift+ArrowUp');
    const high = cropMode().draft;
    expect(high.y).toBeCloseTo(0, 4);
    for (let i = 0; i < 8; i++) await press('Alt+ArrowRight');
    const grown = cropMode().draft;
    expect(grown.x).toBeCloseTo(high.x, 4);
    expect(grown.w).toBeCloseTo(start.w, 3);
  });

  it('the box follows the picture when the Frame tab changes it underneath: the Straighten slider, a turn', async () => {
    await openEdit('Frame');
    await press('KeyC');
    // The slider dragged to 10°, as the mouse does: the box goes in with the picture.
    await s().control('straighten', { type: 'set', value: 10 }, true);
    await settle();
    close(cropMode().draft, layout().crop);
    expect(cropMode().draft.w).toBeLessThan(0.85);
    // Off the centre, then a quarter turn and back: the box turns with the view, and comes back.
    for (let i = 0; i < 6; i++) await press('Alt+Shift+ArrowRight');
    await press('Shift+ArrowLeft');
    const box = cropMode().draft;
    await s().control('rotate', { type: 'set', value: '90' });
    await settle();
    expect(cropMode().turn.rotate90).toBe(1);
    await s().control('rotate', { type: 'set', value: '0' });
    await settle();
    close(cropMode().draft, box);
  });

  it('on a mirrored scan the view shows the frame flipped back, and the frame’s own flip undoes it', async () => {
    await openEdit('Frame');
    // The scan's setup captures film mirrored (FR-GEO-03).
    useApp.setState({ pendingSetup: { scan: 'cs-1', name: 'Scan 1', setup: 'old', again: false } });
    await s().applySetup();
    await settle();
    expect(layout().turn).toEqual({ rotate90: 0, flip: true });
    // `]` turns it a quarter clockwise as shown, `[` back.
    await press('BracketRight');
    expect(frame().controls.rotate).toBe('90');
    expect(frame().edit.geometry.rotate90).toBe(3); // before the flip: three turns, then mirrored
    await press('BracketLeft');
    expect(frame().controls.rotate).toBe('0');
    await press('KeyC');
    expect(cropMode().turn).toEqual({ rotate90: 0, flip: true });
    // Off the centre, then the frame's flip: the box flips with the view, and comes back.
    for (let i = 0; i < 6; i++) await press('Alt+Shift+ArrowRight');
    await press('Shift+ArrowLeft');
    const box = cropMode().draft;
    await s().control('flip', { type: 'set', value: true });
    await settle();
    expect(cropMode().turn).toEqual({ rotate90: 0, flip: false });
    close(cropMode().draft, { ...box, x: 1 - box.x - box.w });
    await s().control('flip', { type: 'set', value: false });
    await settle();
    close(cropMode().draft, box);
  });

  it('a box shrunk by straightening grows back when straightened back: in the mode, and once applied', async () => {
    await openEdit('Frame');
    await press('KeyC');
    // A box set by hand: the right edge pulled in.
    for (let i = 0; i < 3; i++) await press('Alt+Shift+ArrowRight');
    await settle();
    const set = cropMode().draft;
    // Straightened far, it shrinks to stay inside the picture; straightened back, it's its size again.
    await s().control('straighten', { type: 'set', value: 10 }, true);
    await settle();
    expect(cropMode().draft.w).toBeLessThan(set.w - 0.01);
    await s().control('straighten', { type: 'set', value: 0 }, true);
    await settle();
    close(cropMode().draft, set);
    // Applied while tilted: straightened back outside the mode, it grows back too.
    await s().control('straighten', { type: 'set', value: 10 }, true);
    await settle();
    await press('Enter');
    expect(s().mode).toBeNull();
    await s().control('straighten', { type: 'set', value: 0 }, true);
    await settle();
    close(layout().crop, set);
  });

  it('Ctrl+Z undoes in the mode, newest first: the box’s moves, and a run of straightening, which the frame’s undo takes back', async () => {
    await openEdit('Frame');
    const clock = holdClock();
    await press('KeyC');
    const start = cropMode().draft;
    for (let i = 0; i < 3; i++) await press('Alt+Shift+ArrowRight');
    const pulled = cropMode().draft;
    await press('Shift+ArrowLeft');
    await settle();
    const moved = cropMode().draft;
    expect(moved.x).toBeCloseTo(0, 6);
    // A second later, a move that can't move, against the picture's edge: not a step.
    clock.later();
    await press('ArrowLeft');
    close(cropMode().draft, moved);
    // Straightened twice in a run: one change to the frame. The box fits the turned picture again.
    await press('Period');
    await press('Period');
    await settle();
    expect(frame().controls.straighten).toBeCloseTo(0.2);
    const straightened = cropMode().draft;
    expect(straightened.w).toBeLessThan(moved.w);

    await press('Ctrl+KeyZ');
    expect(frame().controls.straighten).toBeCloseTo(0);
    close(cropMode().draft, moved);
    await press('Ctrl+KeyZ');
    close(cropMode().draft, pulled);
    await press('Ctrl+KeyZ');
    close(cropMode().draft, start);
    await press('Ctrl+KeyZ');
    close(cropMode().draft, start);
    expect(s().mode).not.toBeNull();

    for (let i = 0; i < 3; i++) await press('Ctrl+Shift+KeyZ');
    expect(frame().controls.straighten).toBeCloseTo(0.2);
    close(cropMode().draft, straightened);
    // ↵ is one change; Edit's Ctrl+Z takes the crop back, then the straightening.
    await press('Enter');
    expect(frame().edit.geometry.crop).not.toBeNull();
    await press('Ctrl+KeyZ');
    expect(frame().edit.geometry.crop).toBeNull();
    expect(frame().controls.straighten).toBeCloseTo(0.2);
    await press('Ctrl+KeyZ');
    expect(frame().controls.straighten).toBeCloseTo(0);
  });

  it('the mode’s undo takes back only its own straightening: never a change made in the sidebar since (#358)', async () => {
    await openEdit('Frame');
    await press('KeyC');
    await press('Period');
    await settle();
    expect(frame().controls.straighten).toBeCloseTo(0.1);
    // The sidebar's flip, with the mode open: a change the mode didn't make.
    await s().control('flip', { type: 'nudge', direction: 'increase', coarse: false });
    expect(frame().edit.geometry.flip).toBe(true);
    const flipped = frame().edit;
    await press('Ctrl+KeyZ');
    expect(frame().edit).toEqual(flipped);
    expect(s().toastMsg).toBe('The frame has changed outside the mode since: that step can’t be undone here');
  });

  it('`,` `.` straighten; ⌫ goes back to the detected frame; Esc cancels', async () => {
    await openEdit('Frame');
    await press('KeyC');
    await press('Period');
    await press('Shift+Period');
    expect(frame().controls.straighten).toBeCloseTo(1.1);
    // No orientation of its own: the frame's, as the quarter turns leave it.
    expect(frame().controls).not.toHaveProperty('orientation');
    expect(aspectOf(cropMode().draft, layout().frameSize)).toBeCloseTo(3 / 2, 2);
    // Esc leaves the crop as it was; the straightening stays.
    await press('Escape');
    expect(s().mode).toBeNull();
    expect(frame().edit.geometry.crop).toBeNull();
    // A crop set, then back to the detected frame with ⌫ and ↵.
    await press('KeyC');
    await press('Alt+Shift+ArrowDown');
    await press('Enter');
    expect(frame().edit.geometry.crop).not.toBeNull();
    await press('KeyC');
    await press('Backspace');
    expect(cropMode().reset).toBe(true);
    await press('Enter');
    expect(frame().edit.geometry.crop).toBeNull();
  });
});

describe('the frame’s corners', () => {
  it('CHECK CROP shows where detection was unsure: Review’s captions and Edit’s frame panel', async () => {
    await s().openScan('cs', 21);
    render(<App />);
    await settle();
    expect(document.querySelectorAll('[data-component="CheckCropNote"]')).toHaveLength(1);
    useApp.setState({ screen: 'detail' });
    await settle();
    expect(document.querySelector('[data-component="SidebarFrame"] [data-component="CheckCropNote"]')).not.toBeNull();
  });

  it('⇧C opens it from any tab, as C opens crop mode; Esc cancels', async () => {
    await openEdit('Lab', 21);
    await press('Shift+KeyC');
    expect(s().mode).toMatchObject({ kind: 'corners', selected: 0 });
    expect(document.querySelector('[data-component="CornersOverlay"]')).not.toBeNull();
    await press('Escape');
    expect(s().mode).toBeNull();
    expect(frame().edit.geometry.corners?.origin).toBe('unsure');
  });

  it('Tab chooses a corner and the arrows move it; ↵ places them, and CHECK CROP goes', async () => {
    await openEdit('Frame', 21);
    expect(frame().edit.geometry.corners?.origin).toBe('unsure');
    runCommand('edit.corners');
    await settle();
    expect(s().mode).toMatchObject({ kind: 'corners', selected: 0, negative: true });
    expect(document.querySelector('[data-component="CornersOverlay"]')).not.toBeNull();
    expect(document.querySelector('[data-component="ModeBar"]')?.textContent).toContain('Detection was unsure');
    // Round the frame: the top side, then the top right corner.
    await press('Tab');
    await press('Tab');
    expect(cornersMode().selected).toBe(2);
    expect(document.querySelector('[data-component="ModeBar"]')?.textContent).toContain('Top right corner');
    const before = cornersMode().draft[1];
    await press('Shift+ArrowUp');
    expect(cornersMode().draft[1][1]).toBeLessThan(before[1]);
    await press('KeyN');
    expect(cornersMode().negative).toBe(false);
    await press('Enter');
    expect(s().mode).toBeNull();
    expect(frame().edit.geometry.corners?.origin).toBe('placed');
    // ⇧: ten of the capture's pixels (6000 × 4000).
    expect(layout().corners[1][1]).toBeCloseTo(before[1] - 10 / 4000, 5);
    expect(document.querySelector('[data-component="SidebarFrame"] [data-component="CheckCropNote"]')).toBeNull();
  });

  it('a side moves square to itself, a pixel a press; = and − step it to the next edge found (FR-GEO-09, -10)', async () => {
    await openEdit('Frame');
    runCommand('edit.corners');
    await settle();
    expect(document.querySelectorAll('[data-component="SideHandle"]')).toHaveLength(4);
    expect(document.querySelectorAll('[data-component="FoundEdges"] line').length).toBeGreaterThan(0);
    // A corner has no next edge.
    const start = cornersMode().draft;
    await press('Equal');
    expect(cornersMode().draft).toBe(start);
    await press('Tab');
    expect(cornersMode().selected).toBe(1);
    expect(document.querySelector('[data-component="ModeBar"]')?.textContent).toContain('Top side');
    // Down a pixel; across, a top side doesn't move.
    await press('ArrowDown');
    const down = cornersMode().draft;
    expect(down[0][1]).toBeCloseTo(start[0][1] + 1 / 4000, 6);
    expect(down[1][1]).toBeCloseTo(start[1][1] + 1 / 4000, 6);
    expect(down.slice(2)).toEqual(start.slice(2));
    await press('ArrowRight');
    expect(cornersMode().draft).toBe(down);
    // Out to the frame's own edge, then to the film's; in again, back to the frame's.
    await press('Equal');
    await settle();
    const edge = cornersMode().draft;
    expect(edge[0][1]).toBeCloseTo(0.2, 4);
    expect(edge[1][1]).toBeCloseTo(0.2, 4);
    await press('Equal');
    await settle();
    expect(cornersMode().draft[0][1]).toBeCloseTo(0.0625, 4);
    await press('Minus');
    await settle();
    expect(cornersMode().draft).toEqual(edge);
    // Each step is one to undo.
    await press('Ctrl+KeyZ');
    expect(cornersMode().draft[0][1]).toBeCloseTo(0.0625, 4);
  });

  it('a side let go near an edge goes onto it, in the drag’s one step; with Alt, where the hand let go', async () => {
    await openEdit('Frame');
    runCommand('edit.corners');
    await settle();
    // The top on the frame's edge, at 0.2 down.
    await press('Tab');
    await press('Equal');
    await settle();
    const edge = cornersMode().draft;
    const near = edge.map(([x, y], i) => (i < 2 ? [x, y + 3 / 4000] : [x, y])) as typeof edge;
    const drag = Symbol('drag');
    s().setSide(0, near, drag);
    await s().dropHandle(drag, 6 / 6000);
    sameQuad(cornersMode().draft, edge);
    // The drag and its fit: one step.
    await press('Ctrl+KeyZ');
    expect(cornersMode().draft).toEqual(edge);
    expect(s().toastMsg).toBe('Undo');
    // Further than the tolerance, or with Alt: where the hand let go.
    const far = edge.map(([x, y], i) => (i < 2 ? [x, y + 9 / 4000] : [x, y])) as typeof edge;
    const again = Symbol('drag');
    s().setSide(0, far, again);
    await s().dropHandle(again, 6 / 6000);
    expect(cornersMode().draft).toEqual(far);
    const alt = Symbol('drag');
    s().setSide(0, near, alt);
    await s().dropHandle(alt, null);
    expect(cornersMode().draft).toEqual(near);
  });

  it('the loupe shows the capture round the corner from its full resolution, and a corner moved once it settles (#321)', async () => {
    const region = vi.spyOn(backend().previews, 'region');
    const sharp = () => document.querySelector('[data-component="Loupe"] [data-role="loupe-full-res"]');
    const settled = holdSettle();
    await openEdit('Frame');
    runCommand('edit.corners');
    await settle();
    const loupe = document.querySelector<HTMLElement>('[data-component="Loupe"]')!;
    // The negative, as the mode shows it, round the selected corner, at the device pixels the loupe covers.
    const asked = () => region.mock.calls.at(-1)!;
    const [ref, rev, rect, px, before, view] = asked();
    expect([ref.frame, rev, before, view]).toEqual([frame().id, frame().rev, null, 'negative']);
    const inside = () => {
      const [x, y] = cornersMode().draft[cornersMode().selected];
      const r = asked()[2];
      return x > r.x && x < r.x + r.w && y > r.y && y < r.y + r.h;
    };
    expect(inside()).toBe(true);
    expect(Math.max(px.w, px.h)).toBe(Math.round(parseFloat(loupe.style.width) * devicePixelRatio));
    expect(sharp()).not.toBeNull();
    // A corner moved: the drawn capture magnified meanwhile, its full resolution once it has stayed put.
    await press('ArrowRight');
    expect(sharp()).toBeNull();
    await settled();
    expect(sharp()).not.toBeNull();
    expect(asked()[2]).not.toEqual(rect);
    expect(inside()).toBe(true);
    region.mockRestore();
  });

  it('Ctrl = zooms the capture on the selected handle, and its loupe goes', async () => {
    await openEdit('Frame');
    runCommand('edit.corners');
    await settle();
    expect(document.querySelector('[data-component="Loupe"]')).not.toBeNull();
    await press('Ctrl+Equal');
    expect(cornersMode().zoom).toBe(2);
    expect(document.querySelector('[data-component="ModeBar"]')?.textContent).toContain('· 2×');
    expect(document.querySelector('[data-component="Loupe"]')).toBeNull();
    await press('Ctrl+Minus');
    expect(cornersMode().zoom).toBe(1);
  });

  it('zoomed, the capture in sight comes from its full resolution once the zoom settles (#469)', async () => {
    const region = vi.spyOn(backend().previews, 'region');
    const sharp = () => document.querySelector('[data-role="zoom-full-res"]');
    const asked = () => region.mock.calls.at(-1)!;
    const settled = holdSettle();
    await openEdit('Frame');
    runCommand('edit.corners');
    await settle();
    expect(sharp()).toBeNull();
    // The enlarged capture at once, its full resolution once the zoom has stayed put.
    await press('Ctrl+Equal');
    expect(sharp()).toBeNull();
    await settled();
    expect(sharp()).not.toBeNull();
    // Half the capture each way, round the selected corner, at the device pixels of the light table's box.
    const [ref, rev, rect, px, before, view] = asked();
    expect([ref.frame, rev, before, view]).toEqual([frame().id, frame().rev, null, 'negative']);
    expect([rect.w, rect.h].map((v) => v.toFixed(6))).toEqual(['0.500000', '0.500000']);
    const [x, y] = cornersMode().draft[0];
    expect(x > rect.x && x < rect.x + rect.w && y > rect.y && y < rect.y + rect.h).toBe(true);
    const box = document.querySelector<HTMLElement>('[data-component="CaptureView"]')!;
    expect(px).toEqual({
      w: Math.round(parseFloat(box.style.width) * devicePixelRatio),
      h: Math.round(parseFloat(box.style.height) * devicePixelRatio),
    });
    // A corner moved in sight: the view, and the part asked for, stay.
    const calls = region.mock.calls.length;
    await press('ArrowRight');
    await settled();
    expect(sharp()).not.toBeNull();
    for (const c of region.mock.calls.slice(calls)) expect(c[2]).toEqual(rect);
    // The converted capture (N), the same part of it.
    await press('KeyN');
    await settled();
    expect(asked()[5]).toBe('capture');
    // Back to 1×: the loupe's region, none of the zoom's.
    await press('Ctrl+Minus');
    expect(sharp()).toBeNull();
    region.mockRestore();
  });

  it('Ctrl+Z undoes in the mode, newest first: a drag, a run of one key, ⌫; Ctrl+⇧+Z redoes; ↵ is one change', async () => {
    await openEdit('Frame', 21);
    holdClock();
    runCommand('edit.corners');
    await settle();
    const start = cornersMode().draft;
    // A run of one key on the first corner: one step.
    for (let i = 0; i < 3; i++) await press('ArrowRight');
    const nudged = cornersMode().draft;
    expect(nudged[0][0]).toBeGreaterThan(start[0][0]);
    // The second corner, dragged: one step, however many moves. A press alone only selects.
    const drag = Symbol('drag');
    s().setCorner(1, start[1]);
    expect(cornersMode().draft).toBe(nudged);
    s().setCorner(1, [0.8, 0.2], drag);
    s().setCorner(1, [0.75, 0.25], drag);
    const dragged = cornersMode().draft;
    // How the capture shows isn't a step.
    await press('KeyN');
    await press('Backspace');
    expect(cornersMode().detected).toBe(true);

    await press('Ctrl+KeyZ');
    expect(cornersMode()).toMatchObject({ draft: dragged, detected: false, negative: false });
    expect(s().toastMsg).toBe('Undo');
    await press('Ctrl+KeyZ');
    expect(cornersMode()).toMatchObject({ draft: nudged, selected: 2 });
    await press('Ctrl+KeyZ');
    expect(cornersMode()).toMatchObject({ draft: start, selected: 0 });
    // No further back than where the mode opened: the frame's own changes are Edit's.
    const steps = frame().steps;
    await press('Ctrl+KeyZ');
    expect(cornersMode().draft).toEqual(start);
    expect(frame().steps).toEqual(steps);

    await press('Ctrl+Shift+KeyZ');
    expect(cornersMode().draft).toEqual(nudged);
    await press('Ctrl+Shift+KeyZ');
    expect(cornersMode().draft).toEqual(dragged);
    // A change by hand ends what could be redone: the right side, a pixel right.
    await press('Tab');
    await press('ArrowRight');
    const last = cornersMode().draft;
    await press('Ctrl+Shift+KeyZ');
    expect(cornersMode().draft).toBe(last);

    // ↵ places them as one change, which Edit's Ctrl+Z undoes.
    await press('Enter');
    expect(frame().edit.geometry.corners?.origin).toBe('placed');
    await press('Ctrl+KeyZ');
    expect(frame().edit.geometry.corners?.origin).toBe('unsure');
  });

  it('⌫ goes back to the detected corners, and ↵ detects again', async () => {
    await openEdit('Frame', 21);
    runCommand('edit.corners');
    await settle();
    await press('ArrowRight');
    await press('Enter');
    expect(frame().edit.geometry.corners?.origin).toBe('placed');
    runCommand('edit.corners');
    await settle();
    await press('Backspace');
    expect(cornersMode().detected).toBe(true);
    await press('Enter');
    expect(frame().edit.geometry.corners?.origin).toBe('unsure');
    expect(s().toastMsg).toBe('Frame 22 back on its detected corners');
  });
});

describe('the Frame tab', () => {
  it('perspective, as a control (FR-LENS-04)', async () => {
    await openEdit('Frame');
    expect(document.querySelector('[data-component="DetailControls"]')?.textContent).toContain('DETECTED');
    await focusControl('perspective');
    await press('ArrowUp');
    expect(frame().controls.perspective).toBe('off');
  });

  it('a frame with placed corners is used as the frame reference, as one change, and its button says what it does (FR-GEO-11)', async () => {
    await openEdit('Frame', 21);
    const button = () =>
      [...document.querySelectorAll('[data-component="DetailControls"] button')].find((b) =>
        b.textContent?.includes('as frame reference'),
      ) as HTMLButtonElement | undefined;
    // Only corners placed by hand.
    expect(button()).toBeUndefined();
    runCommand('edit.corners');
    await settle();
    await press('ArrowRight');
    await press('Enter');
    await settle();
    expect(button()?.textContent).toContain('Use as frame reference');
    const tip = () => document.querySelector('[data-component="InfoTipPopover"]')?.textContent;
    fireEvent.mouseEnter(button()!);
    expect(tip()).toMatch(/^Places the roll’s other frames marked CHECK CROP at this frame’s size/);
    fireEvent.mouseLeave(button()!);
    expect(tip()).toBeUndefined();
    button()!.click();
    await settle();
    expect(frame().edit.geometry.teaches).toBe(true);
    expect(document.querySelector('[data-component="DetailControls"]')?.textContent).toContain(
      'PLACED by hand · frame reference',
    );
    expect(button()?.textContent).toContain('Stop using as frame reference');
    fireEvent.mouseEnter(button()!);
    expect(tip()).toBe('The roll’s frames marked CHECK CROP go back to where Halid found them.');
    fireEvent.mouseLeave(button()!);
    // One undo takes it back, and the corners stay.
    await press('Ctrl+KeyZ');
    expect(frame().edit.geometry.teaches).toBeFalsy();
    expect(frame().edit.geometry.corners?.origin).toBe('placed');
  });
});

describe('flipping the whole scan', () => {
  it('is offered once a second frame is flipped by hand; ⇧H flips the rest, and one undo takes it back', async () => {
    await openEdit('Frame');
    // Frames 16 to 18, flipped against their captures or not (FR-GEO-03).
    const shown = () => [15, 16, 17].map((i) => d().frames[d().open!.frameIds[i]].layout!.turn.flip);
    await press('KeyH');
    expect(s().toastMsg ?? '').not.toContain('Two frames flipped');
    await press('ArrowRight');
    await press('KeyH');
    expect(s().toastMsg).toBe(
      `Two frames flipped. Is the whole roll mirrored? ${keyLabel('edit.flipScan')} flips every frame of the scan.`,
    );
    expect(shown()).toEqual([true, true, false]);
    await press('Shift+KeyH');
    expect(shown()).toEqual([true, true, true]);
    // The scan's setup takes the side, for the next import.
    expect(s().toastMsg).toBe('The whole scan is flipped, and new scans with Copy stand · Valoi start that way');
    expect(d().setups.find((x) => x.id === 'valoi')!.mirrored).toBe(true);
    await press('Ctrl+KeyZ');
    expect(shown()).toEqual([true, true, false]);
  });
});

describe('turning the whole scan', () => {
  it('⇧] turns every frame 180° on top of its own turns; one undo takes it back', async () => {
    await openEdit('Frame');
    // Frames 16 to 18, as their views turn them (FR-GEO-12).
    const shown = () => [15, 16, 17].map((i) => d().frames[d().open!.frameIds[i]].layout!.turn.rotate90);
    await press('BracketRight');
    expect(shown()).toEqual([1, 0, 0]);
    await press('Shift+BracketRight');
    expect(shown()).toEqual([3, 2, 2]);
    expect(s().toastMsg).toBe('The whole scan is turned 180°');
    expect(frame().edit.geometry.rotate90).toBe(1);
    await press('Ctrl+KeyZ');
    expect(shown()).toEqual([1, 0, 0]);
  });
});
