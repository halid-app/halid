// The mock's captures: each RAW file a photo of the frame on its strip in a
// holder (a 35mm strip with sprocket holes and edge print, or a 120 strip
// with a plain edge). The mock's previews draw it; its "detection" finds the
// frame on it, and its base eyedropper says what a region lies on.
import type { Crop, FrameLayout, Surface } from '../backend/contract.gen';
import type { Quad } from '../domain/region';
import tokens from '../styles/design-tokens.json';

/** Where things lie on a capture, normalised to it. */
export interface MockCapture {
  frame: Crop;
  /** The film strip's top and bottom. */
  strip: [number, number];
  /** Sprocket holes (35mm). */
  holes: Crop[];
  /** The gap between frames. */
  gap: number;
}

/** The mock's captures are a 24 MP camera's, 6000 × 4000. */
export const CAPTURE: [number, number] = [6000, 4000];
const CAPTURE_ASPECT = CAPTURE[0] / CAPTURE[1];

/** A capture of a frame of this aspect, on 35mm (`sprockets`) or 120. */
export function mockCapture(aspect: number, sprockets: boolean): MockCapture {
  const h = sprockets ? 0.6 : 0.78;
  const w = (h * aspect) / CAPTURE_ASPECT;
  const frame = { x: 0.5 - w / 2, y: sprockets ? 0.2 : 0.11, w, h };
  const holes: Crop[] = [];
  if (sprockets) {
    const pitch = 0.0792;
    for (let x = frame.x - pitch * 8; x < 1.04; x += pitch)
      if (x > -0.06) holes.push({ x, y: 0.1125, w: 0.0467, h: 0.0495 }, { x, y: 0.838, w: 0.0467, h: 0.0495 });
  }
  return {
    frame,
    strip: sprockets ? [0.0625, 0.9375] : [0.07, 0.93],
    holes,
    gap: sprockets ? 0.033 : 0.05,
  };
}

/** The frame's corners as the mock's detection finds them: a little off when it's unsure. */
export function mockCorners({ frame: f }: MockCapture, unsure: boolean): Quad {
  const u = unsure ? 0.018 : 0;
  return [
    [f.x + 0.003 + u, f.y + 0.009 + u],
    [f.x + f.w + 0.002, f.y - 0.004 + u * 0.4],
    [f.x + f.w - 0.003 - u * 0.6, f.y + f.h + 0.003],
    [f.x - 0.004, f.y + f.h - 0.006 - u],
  ];
}

/**
 * The lines the mock's detection finds that could be the frame's sides, per side (top, right, bottom, left), in
 * the pixels of a capture of `size`: the frame's own edges, and the film's edge or the next frame's beyond each.
 */
export function mockEdges({ frame: f, strip, gap }: MockCapture, [w, h]: [number, number]): FrameLayout['edges'] {
  const across = (y: number): [[number, number], [number, number]] => [
    [0, y * h],
    [w, y * h],
  ];
  const down = (x: number): [[number, number], [number, number]] => [
    [x * w, 0],
    [x * w, h],
  ];
  return [
    [across(f.y), across(strip[0])],
    [down(f.x + f.w), down(f.x + f.w + gap)],
    [across(f.y + f.h), across(strip[1])],
    [down(f.x), down(f.x - gap)],
  ];
}

const inside = (r: Crop, [x, y]: [number, number]) => x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h;

const neighbours = (c: MockCapture): Crop[] => [
  { ...c.frame, x: c.frame.x - c.gap - c.frame.w },
  { ...c.frame, x: c.frame.x + c.frame.w + c.gap },
];

/** What lies at a point of the capture. */
export function surfaceAt(c: MockCapture, p: [number, number]): Surface {
  if (p[1] < c.strip[0] || p[1] > c.strip[1]) return 'holder';
  if (c.holes.some((h) => inside(h, p))) return 'hole';
  if ([c.frame, ...neighbours(c)].some((f) => inside(f, p))) return 'image';
  return 'rebate';
}

const C = tokens.color.capture;

export interface BackdropOptions {
  negative: boolean;
  bw: boolean;
  /** Printed along the edge. */
  stock: string;
  /** The frame's number, printed under it. */
  index: number;
}

/**
 * The capture round the frame, as an SVG image: the holder, the strip, its
 * holes, the neighbouring frames and the edge print. The photo goes on top,
 * where `frame` is. Converted, the clear film is black and the holder white.
 */
export function captureBackdrop(c: MockCapture, o: BackdropOptions): string {
  const [W, H] = [1500, 1000];
  const rect = (r: Crop, fill: string, rx = 0) =>
    `<rect x="${r.x * W}" y="${r.y * H}" width="${r.w * W}" height="${r.h * H}" rx="${rx}" fill="${fill}"/>`;
  const film = o.negative ? (o.bw ? C.rebateBWNegative : C.rebateC41Negative) : '#050505';
  const holder = o.negative ? C.holder : '#e9e9e6';
  const hole = o.negative ? C.sprocketLight : '#050505';
  const next = o.negative ? (o.bw ? '#8d887f' : '#8b4f2a') : '#5a5a58';
  const ink = o.negative ? C.edgePrintNegative : '#c9c9c6';
  const text = (x: number, y: number, t: string) =>
    `<text x="${x * W}" y="${y * H}" font-family="IBM Plex Mono, monospace" font-size="${H * 0.03}" font-weight="600" letter-spacing="2" fill="${ink}">${t}</text>`;
  const top = c.strip[0] + (c.frame.y - c.strip[0]) * 0.45;
  const bottom = c.frame.y + c.frame.h + (c.strip[1] - c.frame.y - c.frame.h) * 0.75;
  const svg = [
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none">`,
    `<rect width="${W}" height="${H}" fill="${holder}"/>`,
    rect({ x: 0, y: c.strip[0], w: 1, h: c.strip[1] - c.strip[0] }, film),
    ...c.holes.map((h) => rect(h, hole, 6)),
    ...neighbours(c).map((f) => rect(f, next)),
    text(c.frame.x + c.frame.w * 0.02, top, o.stock.toUpperCase()),
    text(c.frame.x + c.frame.w * 0.62, top, `▸ ${o.index}A`),
    text(c.frame.x + c.frame.w * 0.45, bottom, String(o.index)),
    `</svg>`,
  ].join('');
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}
