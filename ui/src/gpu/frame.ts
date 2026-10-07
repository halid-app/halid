// Edit's frame on the GPU (FR-VIEW-05, §9.4): one canvas and renderer for
// the app, moved into whichever light table shows the frame. A frame's
// density is fetched once per stage 5 key (the next frame's ahead of
// time); its look on every change. Only the latest draw asked for lands.
// At fit, once the frame settles, a sharp density made from the full-
// resolution frame replaces the detail's, all at once; corrections only
// change the look, so they draw from it at once too.
import { backend, type FrameRef } from '../backend';
import type { BeforeShows } from '../backend/contract.gen';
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

const densityKey = (ref: FrameRef, key: string) => `${ref.scan}/${ref.variant}/${ref.frame}?${key}`;

class FrameRenderer {
  /** Made on first use. */
  private canvasEl: HTMLCanvasElement | null = null;
  private renderer: Renderer | null = null;
  private densities = new Map<string, Promise<Density>>();
  /** The detail densities that have come, by key: what the parity tests read back from. */
  private details = new Map<string, Density>();
  /** Fit's sharp density, for one key at one scale: drawn from once it has come. */
  private sharp: { key: string; scale: number; ready: Density | null } | null = null;
  /** The density in the renderer, and the draw it last finished. */
  private uploaded = '';
  private drawn: GpuDraw | null = null;
  private drawnSize: [number, number] = [0, 0];
  private latest = 0;
  /** Told when the context is lost: previews go back to the CPU. */
  onLost: () => void = () => {};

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
      const shown = this.drawn && densityKey(this.drawn.ref, this.drawn.density);
      while (this.densities.size > KEPT) {
        const old = [...this.densities.keys()].find((o) => o !== shown && o !== k)!;
        this.densities.delete(old);
        this.details.delete(old);
      }
    }
    return d;
  }

  /** Fetch a frame's density ahead of its draw. */
  prefetch(ref: FrameRef, key: string) {
    void this.density(ref, key).catch(() => {});
  }

  /**
   * Draw a frame, shown at `display` screen pixels: the canvas is never
   * larger than the frame's density, and the browser scales it up past
   * that. Resolves true once drawn, false when a later draw took over.
   */
  async draw(d: GpuDraw, display: { width: number; height: number }): Promise<boolean> {
    const token = ++this.latest;
    const gpu = backend().previews.gpu!;
    const k = densityKey(d.ref, d.density);
    const sharp = this.sharp?.key === k ? this.sharp : null;
    const [density, look] = await Promise.all([
      sharp?.ready ?? this.density(d.ref, d.density),
      gpu.look(d.ref, d.rev, d.before).then(decodeLook),
    ]);
    if (token !== this.latest) return false;
    const r = this.r;
    const uploading = sharp?.ready ? `${k}@${sharp.scale}` : k;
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
    return true;
  }

  /** The revision drawn last. */
  drawnRev(): number {
    return this.drawn?.rev ?? -1;
  }

  /** The detail density's width, once it has come: whether fit needs a sharp one. */
  detailWidth(ref: FrameRef, key: string): number | null {
    return this.details.get(densityKey(ref, key))?.width ?? null;
  }

  /**
   * Fit's sharp density for the frame drawn last (§9.4), at `scale` output
   * pixels per full-resolution pixel: fetched once per key and scale, and
   * drawn from once it has all come, in place of the detail's. Resolves
   * true when it was drawn.
   */
  async sharpen(d: GpuDraw, scale: number, display: { width: number; height: number }): Promise<boolean> {
    const k = densityKey(d.ref, d.density);
    if (this.sharp?.key === k && Math.abs(this.sharp.scale - scale) <= scale * 0.01) return false;
    const want = { key: k, scale, ready: null as Density | null };
    this.sharp = want;
    const density = await backend()
      .previews.gpu!.sharp(d.ref, d.density, scale)
      .then(decodeDensity)
      .catch(() => null);
    if (this.sharp !== want || !density) return false;
    want.ready = density;
    // Still the frame on show: drawn again from it, as it was drawn last.
    const drawn = this.drawn;
    return drawn && densityKey(drawn.ref, drawn.density) === k ? this.draw(drawn, display) : false;
  }

  /** The size of the density drawn last: how sharp the frame on show is, and its shape. */
  densitySize(): [number, number] {
    return this.drawnSize;
  }

  /** The drawn frame again, at a new size. */
  resize(display: { width: number; height: number }) {
    if (!this.drawn || !this.renderer) return;
    const k = densityKey(this.drawn.ref, this.drawn.density);
    const sharp = this.sharp?.key === k ? this.sharp.ready : null;
    const d = sharp ? Promise.resolve(sharp) : this.densities.get(k);
    void d?.then((density) => this.renderer && this.present(display, density));
  }

  private present(display: { width: number; height: number }, density: Density) {
    const k = Math.min(1, display.width / density.width, display.height / density.height);
    this.r.show(Math.max(1, Math.round(density.width * k)), Math.max(1, Math.round(density.height * k)));
  }

  /**
   * The last frame drawn, as the renderer drew it at the density's size
   * (8-bit RGBA, rows top first): what the parity tests judge (§12).
   */
  readBack(): { draw: GpuDraw; pixels: Uint8Array } | null {
    if (!this.drawn || !this.renderer) return null;
    // The parity tests judge the shader against the CPU's detail render: read
    // back from the detail density, whichever is on show; the screen is left as it was.
    const k = densityKey(this.drawn.ref, this.drawn.density);
    const detail = this.details.get(k);
    if (!detail || this.uploaded === k) return { draw: this.drawn, pixels: this.renderer.readPixels() };
    const r = this.renderer;
    r.setDensity(detail);
    r.render();
    const pixels = r.readPixels();
    const sharp = this.sharp?.key === k ? this.sharp.ready : null;
    if (sharp) {
      r.setDensity(sharp);
      r.render();
    } else this.uploaded = k;
    return { draw: this.drawn, pixels };
  }
}

/** The app's one GPU frame renderer, made on first use. */
let instance: FrameRenderer | null = null;
export const gpuFrame = (): FrameRenderer => (instance ??= new FrameRenderer());

// The real-app tests' builds (`vite build --mode e2e`): the parity tests
// read the GPU's frame back through this (SPEC §12).
if (import.meta.env.MODE === 'e2e')
  (window as unknown as { filmConverterGpu: unknown }).filmConverterGpu = {
    readBack: () => instance?.readBack() ?? null,
    /** The revision drawn last, without reading the pixels back. */
    drawnRev: () => instance?.drawnRev() ?? -1,
    /** The density the frame was drawn from last: fit's sharp one, or the detail's. */
    densitySize: () => instance?.densitySize() ?? [0, 0],
  };
