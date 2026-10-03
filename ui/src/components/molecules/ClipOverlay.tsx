import type { CSSProperties } from 'react';
import { clipPct } from '../../domain/exposure';
import tokens from '../../styles/design-tokens.json';

const { clipHighlights, clipShadows } = tokens.color.overlay;

/** A pattern shown where a mask image is opaque, stretched over the frame. */
const masked = (pattern: string, mask: string): CSSProperties => ({
  background: pattern,
  maskImage: `url("${mask}")`,
  maskSize: '100% 100%',
  WebkitMaskImage: `url("${mask}")`,
  WebkitMaskSize: '100% 100%',
});

interface ClipOverlayProps {
  /** Where the render clips, as mask images (`Previews.clipMask`). */
  highlights: string;
  shadows: string;
}

/**
 * Clipping warnings over the frame (FR-VIEW-04): stripes where highlights
 * turn pure white, dots where shadows turn pure black. Patterns, not
 * colours: nothing on a photo is orange.
 */
export function ClipOverlay({ highlights, shadows }: ClipOverlayProps) {
  return (
    <>
      <div
        data-component="ClipOverlay"
        data-kind="highlights"
        className="pointer-events-none absolute inset-0"
        style={masked(clipHighlights, highlights)}
      />
      <div
        data-component="ClipOverlay"
        data-kind="shadows"
        className="pointer-events-none absolute inset-0"
        style={masked(clipShadows, shadows)}
      />
    </>
  );
}

/** What the patterns mean, with how much of the frame clips at each end. */
export function ClipLegend({ lo, hi }: { lo: number; hi: number }) {
  return (
    <div data-component="ClipLegend" className="flex flex-none flex-wrap gap-x-3.5 gap-y-1 text-[11.5px] text-fg-soft">
      <span className="flex items-center gap-1.5">
        <span
          className="h-2.5 w-3.5 border border-line-emphasis"
          style={{ background: 'repeating-linear-gradient(45deg,#000 0 2px,var(--color-on-photo) 2px 6px)' }}
        />
        Stripes: highlights clipped {clipPct(hi)}
      </span>
      <span className="flex items-center gap-1.5">
        <span
          className="h-2.5 w-3.5 border border-line-emphasis"
          style={{ background: 'radial-gradient(circle,var(--color-on-photo) 0 1.4px,#000 1.8px) 0 0/5px 5px' }}
        />
        Dots: shadows clipped {clipPct(lo)}
      </span>
    </div>
  );
}
