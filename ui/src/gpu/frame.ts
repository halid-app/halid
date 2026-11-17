// Edit's frame on the GPU (FR-VIEW-05, §9.4): one canvas and renderer for
// the app, moved into whichever light table shows the frame. A frame's
// density is fetched once per stage 5 key (the next frame's ahead of
// time); its look on every change. Only the latest draw asked for lands.
// At fit, once the frame settles, a sharp density made from the decoded
// RAW replaces the detail's, all at once; corrections only change the look,
// so they draw from it at once too. Then the next frame's is fetched ahead:
// stepping on, it's drawn sharp from the start.
import { backend, type FrameRef } from '../backend';
import type { BeforeShows } from '../backend/contract.gen';
import type { Size as Pixels } from '../domain/shape';
import { tileScale } from '../domain/zoom';
import type { Size } from '../lib/size';
import { decodeDensity, decodeLook, type Density } from './format';
import { Renderer } from './renderer';

/** What a draw shows: a frame at a revision, its density by its key, and a before. */
export interface GpuDraw {
  ref: FrameRef;
  density: string;
  rev: number;
  before: BeforeShows | null;
}

/** Densities kept: the active frame's, the next one's, and the last one's. */
const KEPT = 3;

/** Fit's sharp densities kept: the frame on show's, and the one fetched last (the next frame's). */
const SHARP_KEPT = 2;

const frameKey = (ref: FrameRef) => `${ref.scan}/${ref.variant}/${ref.frame}`;
const densityKey = (ref: FrameRef, key: string) => `${frameKey(ref)}?${key}`;

/** Fit for a frame: screen pixels per output pixel, the output's width, and the device pixels it's shown at. */
export interface Fit {
  zoom: number;
  output: number;
  px: Pixels;
}

/**
 * A frame's sharp density at fit (§9.4), for its density key at the device
 * pixels it's shown at: the last that came stays, at its own size, until
 * the one coming has.
 */
interface Sharp {
  key: string;
  px: Pixels;
  coming: Promise<Density | null>;
  ready: { px: Pixels; density: Density } | null;
}

const samePixels = (a: Pixels, b: Pixels) => a.w === b.w && a.h === b.h;
/** How an upload of a sharp density is named: its key and its pixels. */
const sharpName = (k: string, px: Pixels) => `${k}@${px.w}x${px.h}`;

class FrameRenderer {
  /** Made on first use. */
  private canvasEl: HTMLCanvasElement | null = null;
  private renderer: Renderer | null = null;
  private densities = new Map<string, Promise<Density>>();
  /** The detail densities that have come, by key: what the parity tests read back from. */
  private details = new Map<string, Density>();
  /** Fit's sharp densities, by frame: drawn from once they have come. */
  private sharps = new Map<string, Sharp>();
  /** The next frame, at fit: its sharp density is fetched once the frame on show has settled. */
  private ahead: { ref: FrameRef; key: string; fit: Fit } | null = null;
  /** The density key of the frame on show, once it has settled at fit. */
  private settledKey = '';
  /** The density in the renderer, and the draw it last finished. */
  private uploaded = '';
  private drawn: GpuDraw | null = null;
  private drawnSize: [number, number] = [0, 0];
  private latest = 0;
  /** Told when the context is lost: previews go back to the CPU. */
  onLost: () => void = () => {};

  /** The density key of the frame drawn last; null before the first. */
  private get shownKey(): string | null {
    return this.drawn && densityKey(this.drawn.ref, this.drawn.density);
  }

  private get canvas(): HTMLCanvasElement {
    return (this.canvasEl ??= document.createElement('canvas'));
  }

  private get r(): Renderer {
    if (!this.renderer) {
      this.renderer = new Renderer(this.canvas);
      this.renderer.whenLost = () => {
        // That canvas is spent: the next renderer gets a new one.
        this.renderer = null;
        this.uploaded = '';
        this.canvasEl = null;
        this.onLost();
      };
    }
    return this.renderer;
  }

  /** Put the canvas in `el`; the returned function takes it out again. */
  attach(el: HTMLElement): () => void {
    const canvas = this.canvas;
    canvas.dataset.component = 'GpuFrame';
    canvas.className = 'absolute inset-0 size-full';
    el.appendChild(canvas);
    return () => canvas.remove();
  }

  private density(ref: FrameRef, key: string): Promise<Density> {
    const k = densityKey(ref, key);
    let d = this.densities.get(k);
    if (!d) {
      const gpu = backend().previews.gpu!;
      d = gpu.density(ref, key).then(decodeDensity);
      // A failed fetch is tried again next time.
      d.then((density) => this.details.set(k, density)).catch(() => this.densities.delete(k));
      this.densities.set(k, d);
      // The oldest goes, never the one on show: a sharp draw doesn't fetch it again.
      const shown = this.shownKey;
      while (this.densities.size > KEPT) {
        const old = [...this.densities.keys()].find((o) => o !== shown && o !== k)!;
        this.densities.delete(old);
        this.details.delete(old);
      }
    }
    return d;
  }

  /**
   * Fetch the next frame's density ahead of its draw, and at `fit` its
   * sharp one too, once the frame on show has settled: never in its way.
   */
  prefetch(ref: FrameRef, key: string, fit: Fit | null) {
    void this.density(ref, key).catch(() => {});
    this.ahead = fit && { ref, key, fit };
    this.fetchAhead();
  }

  private fetchAhead() {
    const a = this.ahead;
    if (!a || this.settledKey !== this.shownKey) return;
    this.ahead = null;
    void this.density(a.ref, a.key)
      .then((detail) => {
        if (tileScale(a.fit.zoom, detail.width / a.fit.output) !== null)
          void this.sharpOf(a.ref, a.key, a.fit.px, true).coming;
      })
      .catch(() => {});
  }

  /** A frame's sharp density at `px` device pixels: the one kept, else fetched. */
  private sharpOf(ref: FrameRef, key: string, px: Pixels, ahead: boolean): Sharp {
    const f = frameKey(ref);
    const had = this.sharps.get(f);
    const same = had?.key === key ? had : null;
    if (same && samePixels(same.px, px)) return same;
    const s: Sharp = { key, px, ready: same?.ready ?? null, coming: Promise.resolve(null) };
    s.coming = backend()
      .previews.gpu!.sharp(ref, key, px, ahead)
      .then(decodeDensity)
      .then(
        (density) => {
          s.ready = { px, density };
          return density;
        },
        () => {
          // Tried again next time; the one before stays meanwhile.
          if (this.sharps.get(f) === s) {
            if (same) this.sharps.set(f, same);
            else this.sharps.delete(f);
          }
          return null;
        },
      );
    this.sharps.delete(f);
    this.sharps.set(f, s);
    // The oldest goes, never the frame on show's.
    const shown = this.drawn && frameKey(this.drawn.ref);
    while (this.sharps.size > SHARP_KEPT)
      this.sharps.delete([...this.sharps.keys()].find((o) => o !== f && o !== shown)!);
    return s;
  }

  /** A frame's sharp density for its density `key`, once it has come. */
  private sharpReady(ref: FrameRef, key: string) {
    const s = this.sharps.get(frameKey(ref));
    return s?.key === key ? s.ready : null;
  }

  /**
   * Draw a frame, shown at `display` screen pixels: the canvas is never
   * larger than the frame's density, and the browser scales it up past
   * that. Resolves true once drawn, false when a later draw took over.
   */
  async draw(d: GpuDraw, display: Size): Promise<boolean> {
    const token = ++this.latest;
    const gpu = backend().previews.gpu!;
    const k = densityKey(d.ref, d.density);
    const sharp = this.sharpReady(d.ref, d.density);
    // The detail's, drawn from or not: the parity tests read back from it.
    const detail = this.density(d.ref, d.density);
    if (sharp) detail.catch(() => {});
    const [density, look] = await Promise.all([
      sharp?.density ?? detail,
      gpu.look(d.ref, d.rev, d.before).then(decodeLook),
    ]);
    if (token !== this.latest) return false;
    const r = this.r;
    const uploading = sharp ? sharpName(k, sharp.px) : k;
    if (this.uploaded !== uploading) {
      r.setDensity(density);
      this.uploaded = uploading;
    }
    r.setLook(look);
    r.render();
    this.present(display, density);
    this.drawn = d;
    this.drawnSize = [density.width, density.height];
    this.canvas.dataset.frame = d.ref.frame;
    this.canvas.dataset.rev = String(d.rev);
    // It bubbles: a test can hear it from the document, the canvas then wherever it is.
    this.canvas.dispatchEvent(new CustomEvent('fc-drawn', { detail: d, bubbles: true }));
    // Settled before it was drawn: the next frame's sharp density now.
    this.fetchAhead();
    return true;
  }

  drawnRev(): number {
    return this.drawn?.rev ?? -1;
  }

  /** The detail density's width, once it has come: whether fit needs a sharp one. */
  detailWidth(ref: FrameRef, key: string): number | null {
    return this.details.get(densityKey(ref, key))?.width ?? null;
  }

  /**
   * The frame drawn last has settled at fit (§9.4): drawn from its sharp
   * density at `px`, the device pixels it's shown at, when it needs one, in
   * place of the detail's, once that has all come; then the next frame's is
   * fetched ahead. Resolves true when it was drawn again.
   */
  async settled(d: GpuDraw, px: Pixels | null, display: Size): Promise<boolean> {
    const k = densityKey(d.ref, d.density);
    const shown = () => this.shownKey === k;
    let redrawn = false;
    if (px !== null) {
      const s = this.sharpOf(d.ref, d.density, px, false);
      const density = await s.coming;
      // Still the frame on show, not yet drawn from it: drawn again, as it was drawn last.
      if (density && shown() && this.uploaded !== sharpName(k, s.px)) redrawn = await this.draw(this.drawn!, display);
    }
    this.settledKey = k;
    this.fetchAhead();
    return redrawn;
  }

  /** The size of the density drawn last: how sharp the frame on show is, and its shape. */
  densitySize(): [number, number] {
    return this.drawnSize;
  }

  /** The drawn frame again, at a new size. */
  resize(display: Size) {
    if (!this.drawn || !this.renderer) return;
    const sharp = this.sharpReady(this.drawn.ref, this.drawn.density);
    const d = sharp ? Promise.resolve(sharp.density) : this.densities.get(this.shownKey!);
    void d?.then((density) => this.renderer && this.present(display, density));
  }

  private present(display: Size, density: Density) {
    const k = Math.min(1, display.width / density.width, display.height / density.height);
    this.r.show(Math.max(1, Math.round(density.width * k)), Math.max(1, Math.round(density.height * k)));
  }

  /**
   * The last frame drawn, as the renderer draws it from its detail density
   * at that density's size (8-bit RGBA, rows top first): what the parity
   * tests judge against the CPU's detail render (§12). None until the
   * detail has come; the screen is left as it was.
   */
  readBack(): { draw: GpuDraw; pixels: Uint8Array } | null {
    if (!this.drawn || !this.renderer) return null;
    const k = this.shownKey!;
    const detail = this.details.get(k);
    if (!detail) return null;
    const r = this.renderer;
    if (this.uploaded === k) return { draw: this.drawn, pixels: r.readPixels() };
    r.setDensity(detail);
    r.render();
    const pixels = r.readPixels();
    const sharp = this.sharpReady(this.drawn.ref, this.drawn.density);
    if (sharp) {
      r.setDensity(sharp.density);
      r.render();
    } else this.uploaded = k;
    return { draw: this.drawn, pixels };
  }

  /** The frames whose sharp densities have come: the real-app tests' look at the prefetch. */
  sharpFrames(): string[] {
    return [...this.sharps.entries()].filter(([, s]) => s.ready).map(([f]) => f.slice(f.lastIndexOf('/') + 1));
  }
}

/** The app's one GPU frame renderer, made on first use. */
let instance: FrameRenderer | null = null;
export const gpuFrame = (): FrameRenderer => (instance ??= new FrameRenderer());

// The real-app tests' builds (`vite build --mode e2e`): the parity tests
// read the GPU's frame back through this (SPEC §12).
if (import.meta.env.MODE === 'e2e')
  (window as unknown as { halidGpu: unknown }).halidGpu = {
    readBack: () => instance?.readBack() ?? null,
    /** The revision drawn last, without reading the pixels back. */
    drawnRev: () => instance?.drawnRev() ?? -1,
    /** The density the frame was drawn from last: fit's sharp one, or the detail's. */
    densitySize: () => instance?.densitySize() ?? [0, 0],
    sharpFrames: () => instance?.sharpFrames() ?? [],
  };
