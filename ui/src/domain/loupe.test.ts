import { describe, expect, it } from 'vitest';
import {
  LOUPE_SPOTS,
  LOUPE_ZOOM,
  inSight,
  placeLoupe,
  type LoupeLayout,
  type LoupePlace,
  type LoupeSpot,
  type Rect,
} from './loupe';

const HANDLE = 10;
/** 1440×900 with the sidebar: the light table, and a 3:2 capture fitted in its middle. */
const TABLE = { w: 1060, h: 780 };
const CAPTURE = { w: 1012, h: 675 };
/** 960×500, the smallest window, with the widest sidebar. */
const SMALL = { table: { w: 400, h: 380 }, capture: { w: 352, h: 235 } };

type Point = readonly [number, number];
const DETECTED: Point[] = [
  [0.2, 0.2],
  [0.8, 0.2],
  [0.8, 0.8],
  [0.2, 0.8],
];

/** A layout: the corners normalised to the capture, the light table round it. */
function layout(
  corners: readonly Point[],
  { selected = 0, table = TABLE, capture = CAPTURE, controls = [] as Rect[] } = {},
): LoupeLayout {
  const [tx, ty] = [(capture.w - table.w) / 2, (capture.h - table.h) / 2];
  return {
    room: { x: tx, y: ty, ...table },
    handles: corners.map(([x, y]) => ({
      x: x * capture.w - HANDLE / 2,
      y: y * capture.h - HANDLE / 2,
      w: HANDLE,
      h: HANDLE,
    })),
    selected,
    controls: controls.map((c) => ({ ...c, x: c.x + tx, y: c.y + ty })),
  };
}

const spotOf = (p: LoupePlace | null) => p && LOUPE_SPOTS[p.spot];

/** A square quad about the capture's middle, `k` from it each way. */
const square = (k: number): Point[] => [
  [0.5 - k, 0.5 - k],
  [0.5 + k, 0.5 - k],
  [0.5 + k, 0.5 + k],
  [0.5 - k, 0.5 + k],
];

/** Whether the loupe keeps off everything it should: no handle or control under it, the corner and what it shows in sight. */
function keepsOff(l: LoupeLayout, p: LoupePlace): boolean {
  const r = p.d / 2;
  const [cx, cy] = [p.x + r, p.y + r];
  const off = (k: Rect, by: number) =>
    Math.hypot(Math.max(k.x - cx, 0, cx - k.x - k.w), Math.max(k.y - cy, 0, cy - k.y - k.h)) >= r + by;
  const h = l.handles[l.selected];
  const corner = { x: h.x + h.w / 2, y: h.y + h.h / 2, w: 0, h: 0 };
  const inRoom =
    p.x >= l.room.x && p.y >= l.room.y && p.x + p.d <= l.room.x + l.room.w && p.y + p.d <= l.room.y + l.room.h;
  return inRoom && [...l.handles, ...l.controls].every((k) => off(k, 0)) && off(corner, r / LOUPE_ZOOM);
}

describe('placeLoupe', () => {
  it.each([
    ['as detected: top right, where the design has it', DETECTED, 0, [1, 0]],
    [
      'the top right corner dragged under it: top left',
      [DETECTED[0], [0.95, 0.05], DETECTED[2], DETECTED[3]],
      0,
      [0, 0],
    ],
    [
      'a frame wide across the capture, the top corners taken: bottom right',
      [
        [0.02, 0.02],
        [0.98, 0.02],
        [0.98, 0.7],
        [0.02, 0.7],
      ],
      2,
      [1, 1],
    ],
    [
      'all four corners at the capture’s: the top edge’s middle',
      [
        [0, 0],
        [1, 0],
        [1, 1],
        [0, 1],
      ],
      0,
      [0.5, 0],
    ],
    [
      'turned 45°, a corner in each edge’s middle: a corner of the table',
      [
        [0.5, 0.02],
        [0.98, 0.5],
        [0.5, 0.98],
        [0.02, 0.5],
      ],
      0,
      [1, 0],
    ],
  ] as const)('%s', (_, corners, selected, spot) => {
    const l = layout(corners, { selected });
    const p = placeLoupe(l, null);
    expect(spotOf(p)).toEqual(spot);
    expect(p!.d).toBe(176);
    expect(keepsOff(l, p!)).toBe(true);
  });

  it('keeps clear of what it shows round the corner, not only its handle', () => {
    // A corner 108 px below the top right spot's centre: its handle is clear
    // of the ring (88 + 8 px), what the loupe shows round it (17.6 px) isn't.
    const centre = [(CAPTURE.w + TABLE.w) / 2 - 12 - 88, (CAPTURE.h - TABLE.h) / 2 + 12 + 88];
    const corners: Point[] = [
      DETECTED[0],
      [centre[0] / CAPTURE.w, (centre[1] + 108) / CAPTURE.h],
      DETECTED[2],
      DETECTED[3],
    ];
    expect(spotOf(placeLoupe(layout(corners, { selected: 0 }), null))).toEqual([1, 0]);
    expect(spotOf(placeLoupe(layout(corners, { selected: 1 }), null))).toEqual([0, 0]);
  });

  it('keeps off the light table’s controls', () => {
    // The SIDEBAR button, top right, when the sidebar is hidden.
    const button = { x: TABLE.w - 16 - 100, y: 12, w: 100, h: 22 };
    expect(spotOf(placeLoupe(layout(DETECTED, { controls: [button] }), null))).toEqual([0, 0]);
  });

  it('may sit off the capture, anywhere on the light table', () => {
    const p = placeLoupe(layout(DETECTED), null)!;
    // The table's top right, 12 px in: above the capture's top edge here.
    expect(p.x + p.d).toBe(Math.round((CAPTURE.w + TABLE.w) / 2 - 12));
    expect(p.y).toBeLessThan(0);
  });

  it('grows smaller where no spot is free, and goes where nothing is', () => {
    // A small quad in the capture's middle: every spot has a handle near it.
    const l = layout(square(0.2), SMALL);
    const p = placeLoupe(l, null)!;
    expect(p.d).toBeLessThan(176);
    expect(keepsOff(l, p)).toBe(true);
    // No room for even the smallest: no loupe.
    expect(placeLoupe(layout(DETECTED, { table: { w: 100, h: 100 }, capture: { w: 100, h: 67 } }), null)).toBeNull();
  });

  describe('as a corner is dragged', () => {
    it('stays where it is while nothing is under it', () => {
      const l = layout(DETECTED);
      // Kept at the top left, though the top right is free and comes first.
      expect(spotOf(placeLoupe(l, { spot: 1, size: 0 }))).toEqual([0, 0]);
      // Tab to another corner: still there.
      expect(spotOf(placeLoupe({ ...l, selected: 2 }, { spot: 1, size: 0 }))).toEqual([0, 0]);
    });

    it('moves once, and never back, as a handle crosses its spot', () => {
      const places: string[] = [];
      let kept: LoupeSpot | null = null;
      // The top right corner dragged up to the capture's corner and down again, a pixel at a time.
      const path = [...Array(200).keys()].map((i) => 0.2 - (0.2 * i) / 199);
      for (const t of [...path, ...[...path].reverse()]) {
        const l = layout([DETECTED[0], [0.8 + t, t], DETECTED[2], DETECTED[3]], { selected: 1 });
        const p: LoupePlace = placeLoupe(l, kept)!;
        expect(keepsOff(l, p)).toBe(true);
        kept = { spot: p.spot, size: p.size };
        const at = `${p.x},${p.y},${p.d}`;
        if (places.at(-1) !== at) places.push(at);
      }
      expect(places.length).toBe(2);
    });

    it('grows back only well clear of the line, so it doesn’t flicker', () => {
      // The small quad opened out until the full size fits, then closed again, a step at a time.
      const ks = [...Array(161).keys()].map((i) => 0.2 + i * 0.001);
      let kept: LoupeSpot | null = null;
      const walk = (path: number[]) =>
        path.map((k) => {
          const l = layout(square(k), { ...SMALL, selected: 2 });
          const p: LoupePlace = placeLoupe(l, kept)!;
          expect(keepsOff(l, p)).toBe(true);
          kept = { spot: p.spot, size: p.size };
          return { k, d: p.d, at: `${p.spot}/${p.size}` };
        });
      const out = walk(ks);
      const back = walk([...ks].reverse());
      // It grows once on the way out, and shrinks once on the way back, nearer in.
      const changes = (steps: ReturnType<typeof walk>) => steps.filter((s, i) => i > 0 && s.d !== steps[i - 1].d);
      const [grew] = changes(out);
      const [shrank] = changes(back);
      expect(changes(out)).toHaveLength(1);
      expect(changes(back)).toHaveLength(1);
      expect(grew.d).toBe(176);
      expect(shrank.k).toBeLessThan(grew.k - 0.02);
      // Never back to a spot it left, either way.
      for (const steps of [out, back]) {
        const visits = steps.map((s) => s.at).filter((at, i, all) => at !== all[i - 1]);
        expect(new Set(visits).size).toBe(visits.length);
      }
    });
  });

  it('never covers a handle, in any layout', () => {
    // A seeded walk through random corners, windows and selections.
    let seed = 7;
    const random = () => ((seed = (seed * 16807) % 2147483647) - 1) / 2147483646;
    let placed = 0;
    for (let n = 0; n < 3000; n++) {
      const table = { w: Math.round(100 + random() * 1400), h: Math.round(100 + random() * 900) };
      const aspect = 0.6 + random() * 1.2;
      const w = Math.min(table.w - 48, (table.h - 28) * aspect);
      const capture = { w: Math.max(50, w), h: Math.max(50, w / aspect) };
      const corners = [0, 1, 2, 3].map(() => [random(), random()] as Point);
      const l = layout(corners, { table, capture, selected: Math.floor(random() * 4) });
      const p = placeLoupe(
        l,
        random() < 0.5 ? null : { spot: Math.floor(random() * 9), size: Math.floor(random() * 3) },
      );
      if (!p) continue;
      placed++;
      expect(keepsOff(l, p), JSON.stringify({ l, p })).toBe(true);
    }
    // Most layouts have a free spot.
    expect(placed).toBeGreaterThan(2700);
  });
});

/** The loupe's window on the capture, 200 px across at 5×. */
const loupe = (at: Point) =>
  inSight(at, { w: CAPTURE.w * LOUPE_ZOOM, h: CAPTURE.h * LOUPE_ZOOM }, { w: 200, h: 200 }, 2);

describe('what the corners’ loupe and zoom show of the capture', () => {
  it('the part in sight round the corner, at the device pixels it covers 5× up (#321)', () => {
    // 200 px across at 5×: 40 of the capture's 1012 CSS pixels, either side of the middle.
    const { rect, px } = loupe([0.5, 0.5]);
    expect(rect.x).toBeCloseTo(0.5 - 20 / 1012, 6);
    expect(rect.w).toBeCloseTo(40 / 1012, 6);
    expect(rect.h).toBeCloseTo(40 / 675, 6);
    expect(px).toEqual({ w: 400, h: 400 });
  });

  it('never past the capture’s edges: at a corner, the quarter in sight', () => {
    const { rect, px } = loupe([0, 1]);
    expect(rect.x).toBe(0);
    expect(rect.y + rect.h).toBe(1);
    expect(rect.w).toBeCloseTo(20 / 1012, 6);
    expect(px).toEqual({ w: 200, h: 200 });
  });

  it('zoomed on the corners, the light table’s box: the part in sight at the box’s device pixels (#469)', () => {
    // 4× from a quarter across and down: a quarter of the capture, 1012 × 675 CSS pixels at 2×.
    const { rect, px } = inSight([0.25 + 0.125, 0.5 + 0.125], { w: CAPTURE.w * 4, h: CAPTURE.h * 4 }, CAPTURE, 2);
    [rect.x, rect.y, rect.w, rect.h].forEach((v, i) => expect(v).toBeCloseTo([0.25, 0.5, 0.25, 0.25][i], 9));
    expect(px).toEqual({ w: 2024, h: 1350 });
  });
});
