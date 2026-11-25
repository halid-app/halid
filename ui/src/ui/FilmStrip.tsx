import { Fragment, type ReactNode } from 'react';
import { THUMB_STRIP } from '../domain/libraryLayout';
import { cn } from '../lib/cn';
import { SprocketBand } from './SprocketBand';
import { EdgePrint } from './EdgePrint';

interface FilmStripProps {
  keys: readonly string[];
  width: number;
  gap: number;
  sprockets: boolean;
  variant?: 'thumb' | 'review';
  frame: (i: number) => ReactNode;
  /** An `EdgeLabel`. */
  label: (i: number) => ReactNode;
  /** Rendered under the film. */
  children?: ReactNode;
  className?: string;
}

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
