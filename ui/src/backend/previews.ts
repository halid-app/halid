// How frames are drawn. The app serves converted previews through fc://
// (SPEC §9.4); the mock draws placeholder photos with a CSS look that fakes
// the corrections. Components only see a `Picture`.
import type { BeforeShows, Crop, FrameId, ScanId, VariantId } from './contract.gen';
import type { Size } from '../domain/shape';

/** An image, and in the mock the CSS filter and multiply tint that fake its look. */
export interface Picture {
  src: string;
  filter?: string;
  tint?: string;
  /**
   * The mock's capture views: `src` drawn at `inset` (normalised) over this
   * image of the capture round it.
   */
  backdrop?: string;
  inset?: Crop;
  /** Shown until `src` has loaded, or if it can't (Edit's tile, under its detail). */
  placeholder?: string;
  /** Fetched and shown only if `src` can't be: a thumbnail not made yet, its frame's embedded preview (FR-LIB-01). */
  fallback?: string;
}

/** A frame of a variant. `index` is its frame number, from 1. */
export interface FrameRef {
  scan: ScanId;
  variant: VariantId;
  frame: FrameId;
  index: number;
}

/**
 * What a preview shows (SPEC §9.4's views): the frame as it renders; the
 * straightened frame uncropped (crop mode); or the whole capture, as the
 * negative it is or converted (the corners, the base eyedropper).
 */
export type PreviewView = 'final' | 'frame' | 'negative' | 'capture';

/** A clipping mask's end (FR-VIEW-04). */
export type ClipEnd = 'shadows' | 'highlights';

/**
 * How large a preview is asked for (SPEC §9.4): a proxy's own size, the
 * ~1024 px tile or the ~2560 px detail, or exactly the device pixels a view
 * shows the frame at, never more than the frame's own.
 */
export type PreviewSize = 'tile' | 'detail' | Size;

export interface Previews {
  /**
   * A frame of the open scan at render revision `rev`, at a size. `before`
   * (`\` held) is its auto result or its plain inversion (FR-VIEW-01).
   */
  frame(ref: FrameRef, rev: number, size: PreviewSize, before: BeforeShows | null, view?: PreviewView): Picture;
  /**
   * The next frame's final view at `px`, the device pixels it will be shown
   * at (Edit at fit on the CPU), fetched before it's shown: the engine keeps
   * it, so `frame` at that size finds it made, and its decode leaves the
   * frame on show's.
   */
  ahead(ref: FrameRef, rev: number, px: Size): Picture;
  /**
   * Part of a view of the frame from its full resolution: its final view
   * zoomed in (FR-VIEW-03), or its capture under the corners' loupe or
   * zoom (FR-GEO-10). `rect` normalised to the view, `px` the device pixels it's
   * shown at.
   */
  region(ref: FrameRef, rev: number, rect: Crop, px: Size, before: BeforeShows | null, view?: PreviewView): Picture;
  /** Where the detail render clips at one end, as a mask image (FR-VIEW-04). */
  clipMask(ref: FrameRef, rev: number, end: ClipEnd): string;
  /**
   * A small thumbnail of any variant's frame, by its look (the summary's
   * `looks`): the library, the roll page and the sleeves, offline too.
   */
  thumb(ref: FrameRef, look: string): Picture;
  /** A frame's embedded RAW preview, before it is converted (FR-IMP-03). */
  embedded(ref: FrameRef): Picture;
  /**
   * A RAW file's embedded thumbnail, in the folder listed for import, by
   * the listing's path and the file's name: what the folder holds, before
   * it's imported (FR-IMP-01).
   */
  listed(folder: string, file: string): Picture;
  /**
   * A flat-field file's picture, once `checkFlat` has checked it: the light
   * it recorded, as a positive, for the import's setup step (FR-IMP-06).
   */
  flat(path: string): Picture;
  /** What GPU previews draw from (§9.4), where frames have it: the app's, not the mock's. */
  gpu?: GpuSource;
}

/** GPU previews' inputs, in `halid_core::gpu`'s formats (gpu/format.ts). */
export interface GpuSource {
  /** A frame's stage 5 density at detail size; `key` is its `FrameView.density`. */
  density(ref: FrameRef, key: string): Promise<ArrayBuffer>;
  /** A frame's look at revision `rev`, or a before's. */
  look(ref: FrameRef, rev: number, before: BeforeShows | null): Promise<ArrayBuffer>;
  /**
   * Fit's sharp density: the whole final view at `px`, the device pixels
   * it's shown at, from the decoded RAW. Refused when `key` is out of date.
   * `ahead`: the next frame's, which leaves the decoded frame on show where
   * it is.
   */
  sharp(ref: FrameRef, key: string, px: Size, ahead: boolean): Promise<ArrayBuffer>;
}
