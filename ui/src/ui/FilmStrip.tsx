import { Fragment, type ReactNode } from 'react';
import { THUMB_STRIP } from '../domain/libraryLayout';
import { cn } from '../lib/cn';
import { SprocketBand } from './SprocketBand';
import { EdgePrint } from './EdgePrint';

interface FilmStripProps {
  /** One key per frame, in order. */
  keys: readonly string[];
  width: number;
  gap: number;
  /** 35mm perforations; 120 has a plain edge. */
  sprockets: boolean;
  /**
   * `thumb`: library and roll-page strips (small print, no active marking).
   * `review`: Review strips, on the film base edge to edge.
   */
  variant?: 'thumb' | 'review';
  /** The photo of frame `i`. */
  frame: (i: number) => ReactNode;
  /** Its print along the edge: an `EdgeLabel`. */
  label: (i: number) => ReactNode;
  /** Rendered under the film (the Review caption rail). */
  children?: ReactNode;
  className?: string;
}

/** A length of film: the frames on the base, the sprockets and the edge print. Each frame draws itself. */
export function FilmStrip({
  keys,
  width,
  gap,
  sprockets,
  variant = 'thumb',
  frame,
  label,
  children,
  className,
}: FilmStripProps) {
  const pitch = (width + gap) / 8;
  const frames = keys.map((k, i) => <Fragment key={k}>{frame(i)}</Fragment>);
  const labels = keys.map((k, i) => <Fragment key={k}>{label(i)}</Fragment>);

  if (variant === 'thumb') {
    // Its height is the library layout's (thumbStripHeight).
    return (
      <div
        data-component="FilmStrip"
        className={cn('inline-flex flex-col bg-film-base', className)}
        style={{ padding: `0 ${gap}px` }}
      >
        {sprockets ? (
          <SprocketBand pitch={pitch} height={THUMB_STRIP.sprockets} />
        ) : (
          <div style={{ height: THUMB_STRIP.plainEdge }} />
        )}
        <div className="flex" style={{ gap }}>
          {frames}
        </div>
        {sprockets && <SprocketBand pitch={pitch} height={THUMB_STRIP.sprockets} />}
        <EdgePrint gap={gap} height={THUMB_STRIP.edgePrint}>
          {labels}
        </EdgePrint>
      </div>
    );
  }
  return (
    <div data-component="FilmStrip" className={cn('flex flex-col', className)}>
      {sprockets ? <SprocketBand pitch={pitch} base /> : <div className="h-2.5 bg-film-base" />}
      <div className="flex bg-film-base" style={{ gap, padding: `0 ${gap}px` }}>
        {frames}
      </div>
      {sprockets && <SprocketBand pitch={pitch} base />}
      <EdgePrint gap={gap} pad={gap} variant="review" className="bg-film-base">
        {labels}
      </EdgePrint>
      {children}
    </div>
  );
}
