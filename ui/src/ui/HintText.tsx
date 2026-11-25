import type { KeyHint } from '../keys/hints';
import { cn } from '../lib/cn';

interface HintTextProps {
  /** Resolved (`resolveHints`) in the scopes live while they show. */
  hints: readonly KeyHint[];
  /** A gap apart, not run together with "·". */
  spaced?: boolean;
  className?: string;
}

export function HintText({ hints, spaced = false, className }: HintTextProps) {
  return spaced ? (
    <div className={cn('flex gap-4 font-mono text-hint', className)}>
      {hints.map((h) => (
        <span key={h.t}>
          {h.k} {h.t}
        </span>
      ))}
    </div>
  ) : (
    <span className={cn('font-mono text-hint', className)}>{hints.map((h) => `${h.k} ${h.t}`).join(' · ')}</span>
  );
}
