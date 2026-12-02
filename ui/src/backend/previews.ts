// The app serves previews through fc:// (§9.4); the mock fakes the corrections with CSS. Components see a `Picture`.
import type { BeforeShows, Crop, FrameId, ScanId, VariantId } from './contract.gen';
import type { Size } from '../domain/shape';

export interface Picture {
  src: string;
  filter?: string;
  tint?: string;
  /** The mock's capture views: `src` drawn at `inset` (normalised) over this. */
  backdrop?: string;
  inset?: Crop;
  /** Shown until `src` has loaded, or if it can't. */
  placeholder?: string;
  /** Fetched only if `src` can't be: a thumbnail not made yet shows the embedded preview (FR-LIB-01). */
  fallback?: string;
}

/** `index` is its frame number, from 1. */
export interface FrameRef {
  scan: ScanId;
  variant: VariantId;
  frame: FrameId;
  index: number;
}

/** §9.4's views: `frame` is straightened but uncropped (crop mode); the capture is the whole RAW. */
export type PreviewView = 'final' | 'frame' | 'negative' | 'capture';

export type ClipEnd = 'shadows' | 'highlights';

/** The ~1024 px tile, the ~2560 px detail, or the device pixels a view shows (§9.4). */
export type PreviewSize = 'tile' | 'detail' | Size;

export interface Previews {
  /** `before` (`\` held) is its auto result or its plain inversion (FR-VIEW-01). */
  frame(ref: FrameRef, rev: number, size: PreviewSize, before: BeforeShows | null, view?: PreviewView): Picture;
  /** Edit at fit on the CPU: the engine keeps it, so `frame` finds it made, and its decode leaves the one on show's. */
  ahead(ref: FrameRef, rev: number, px: Size): Picture;
  /** From full resolution (FR-VIEW-03, FR-GEO-10); `rect` normalised to the view, `px` in device pixels. */
  region(ref: FrameRef, rev: number, rect: Crop, px: Size, before: BeforeShows | null, view?: PreviewView): Picture;
  /** A mask image (FR-VIEW-04). */
  clipMask(ref: FrameRef, rev: number, end: ClipEnd): string;
  /** Any variant's frame, by the summary's `looks`: offline too. */
  thumb(ref: FrameRef, look: string): Picture;
  embedded(ref: FrameRef): Picture;
  /** A RAW file's embedded thumbnail, in the folder listed for import (FR-IMP-01). */
  listed(folder: string, file: string): Picture;
  /** Once `checkFlat` has checked it: the light it recorded, as a positive (FR-IMP-06). */
  flat(path: string): Picture;
  /** The app's, not the mock's (§9.4). */
  gpu?: GpuSource;
}

/** In `halid_core::gpu`'s formats (gpu/format.ts). */
export interface GpuSource {
  /** At detail size; `key` is its `FrameView.density`. */
  density(ref: FrameRef, key: string): Promise<ArrayBuffer>;
  look(ref: FrameRef, rev: number, before: BeforeShows | null): Promise<ArrayBuffer>;
  /** From the decoded RAW, refused when `key` is out of date; `ahead` leaves the frame on show decoded. */
  sharp(ref: FrameRef, key: string, px: Size, ahead: boolean): Promise<ArrayBuffer>;
}
