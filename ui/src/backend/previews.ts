// How frames are drawn. The app serves converted previews through fc://
// (SPEC §9.4); the mock draws placeholder photos with a CSS look that fakes
// the corrections. Components only see a `Picture`.
import type { Crop, FrameId, ScanId, VariantId } from './contract.gen';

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
  /** Shown until `src` has loaded, or if it can't (the frame's embedded preview, FR-IMP-03). */
  placeholder?: string;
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

export interface Previews {
  /**
   * A frame of the open scan at render revision `rev`: a ~1024 px tile, or
   * a ~2560 px detail preview for Edit. `before` is its auto result (`\`).
   */
  frame(ref: FrameRef, rev: number, size: 'tile' | 'detail', before: boolean, view?: PreviewView): Picture;
  /**
   * A small thumbnail of any variant's frame, by its look (the summary's
   * `looks`): the library, the roll page and the sleeves, offline too.
   */
  thumb(ref: FrameRef, look: string): Picture;
  /** A frame's embedded RAW preview, before it is converted (FR-IMP-03). */
  embedded(ref: FrameRef): Picture;
}
