// Edit's frame on the GPU (FR-VIEW-05, §9.4): one canvas for the app, moved into whichever light table shows it.
import { backend, type FrameRef } from '../backend';
import type { BeforeShows } from '../backend/contract.gen';
import type { Size as Pixels } from '../domain/shape';
import { tileScale } from '../domain/zoom';
import type { Size } from '../lib/size';
import { decodeDensity, decodeLook, type Density } from './format';
import { Renderer } from './renderer';

export interface GpuDraw {
  ref: FrameRef;
  density: string;
  rev: number;
  before: BeforeShows | null;
}

/** The active frame's, the next one's, and the last one's. */
const KEPT = 3;

/** The frame on show's, and the next frame's. */
const SHARP_KEPT = 2;

const frameKey = (ref: FrameRef) => `${ref.scan}/${ref.variant}/${ref.frame}`;
const densityKey = (ref: FrameRef, key: string) => `${frameKey(ref)}?${key}`;

/** Screen pixels per output pixel, the output's width, and the device pixels it's shown at. */
export interface Fit {
  zoom: number;
  output: number;
  px: Pixels;
}

/** At fit (§9.4): the last that came stays, at its own size, until the one coming has. */
interface Sharp {
  key: string;
  px: Pixels;
  coming: Promise<Density | null>;
  ready: { px: Pixels; density: Density } | null;
}

const samePixels = (a: Pixels, b: Pixels) => a.w === b.w && a.h === b.h;
const sharpName = (k: string, px: Pixels) => `${k}@${px.w}x${px.h}`;

class FrameRenderer {
  private canvasEl: HTMLCanvasElement | null = null;
  private renderer: Renderer | null = null;
  private densities = new Map<string, Promise<Density>>();
  /** What the parity tests read back from. */
  private details = new Map<string, Density>();
  private sharps = new Map<string, Sharp>();
  /** Its sharp density is fetched once the frame on show has settled. */
  private ahead: { ref: FrameRef; key: string; fit: Fit } | null = null;
  private settledKey = '';
  private uploaded = '';
  private drawn: GpuDraw | null = null;
  private drawnSize: [number, number] = [0, 0];
  private drawnSharp = false;
  /** The latest draw asked for: on show once it's drawn. */
  private asked: GpuDraw | null = null;
  private latest = 0;
  /** Previews go back to the CPU. */
  onLost: () => void = () => {};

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
      // Kept once it comes, unless dropped meanwhile; a failed fetch is tried again next time.
      d.then((density) => this.densities.get(k) === d && this.details.set(k, density)).catch(() =>
        this.densities.delete(k),
      );
      this.densities.set(k, d);
      // The oldest goes, never the one on show nor the one being drawn: a sharp draw doesn't fetch it again.
      const keep = [this.shownKey, this.asked && densityKey(this.asked.ref, this.asked.density), k];
      while (this.densities.size > KEPT) {
        const old = [...this.densities.keys()].find((o) => !keep.includes(o))!;
        this.densities.delete(old);
        this.details.delete(old);
      }
    }
    return d;
  }

  /** At `fit`, its sharp one too, once the frame on show has settled: never in its way. */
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

  private sharpReady(ref: FrameRef, key: string) {
    const s = this.sharps.get(frameKey(ref));
    return s?.key === key ? s.ready : null;
  }

  /** The canvas is never larger than the density: the browser scales it up past that. False when a later draw took over. */
  async draw(d: GpuDraw, display: Size): Promise<boolean> {
    const token = ++this.latest;
    const gpu = backend().previews.gpu!;
    const k = densityKey(d.ref, d.density);
    this.asked = d;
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
    this.drawnSharp = !!sharp;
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

  /** Whether fit needs a sharp one. */
  detailWidth(ref: FrameRef, key: string): number | null {
    return this.details.get(densityKey(ref, key))?.width ?? null;
  }

  /** At fit (§9.4): redrawn from its sharp density once it has all come, then the next frame's fetched ahead. */
  async settled(d: GpuDraw, px: Pixels | null, display: Size): Promise<boolean> {
    const k = densityKey(d.ref, d.density);
    const shown = () => this.shownKey === k;
    let redrawn = false;
    if (px !== null) {
      const s = this.sharpOf(d.ref, d.density, px, false);
      const density = await s.coming;
      // Still the frame on show and asked for, not yet drawn from it: the latest asked for drawn again, from it.
      const asked = this.asked!;
      if (density && shown() && densityKey(asked.ref, asked.density) === k && this.uploaded !== sharpName(k, s.px))
        redrawn = await this.draw(asked, display);
    }
    this.settledKey = k;
    this.fetchAhead();
    return redrawn;
  }

  densitySize(): [number, number] {
    return this.drawnSize;
  }

  /** The real-app tests' look at fit: drawn from the sharp density, which a 1× screen may make smaller than the detail. */
  isDrawnSharp(): boolean {
    return this.drawnSharp;
  }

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

  /** From the detail density, 8-bit RGBA rows top first, for the parity tests (§12); the screen stays as it was. */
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

  /** The real-app tests' look at the prefetch. */
  sharpFrames(): string[] {
    return [...this.sharps.entries()].filter(([, s]) => s.ready).map(([f]) => f.slice(f.lastIndexOf('/') + 1));
  }
}

let instance: FrameRenderer | null = null;
export const gpuFrame = (): FrameRenderer => (instance ??= new FrameRenderer());

// The parity tests read the GPU's frame back through this (§12).
if (import.meta.env.MODE === 'e2e')
  (window as unknown as { halidGpu: unknown }).halidGpu = {
    readBack: () => instance?.readBack() ?? null,
    drawnRev: () => instance?.drawnRev() ?? -1,
    densitySize: () => instance?.densitySize() ?? [0, 0],
    drawnSharp: () => instance?.isDrawnSharp() ?? false,
    sharpFrames: () => instance?.sharpFrames() ?? [],
  };
