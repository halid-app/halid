import type { KeyHint } from '../keys/hints';
import { cn } from '../lib/cn';

interface HintTextProps {
  /** Resolved (`resolveHints`) in the scopes live while they show. */
  hints: readonly KeyHint[];
  /** Each hint on its own, a gap apart (the queue, the palette, the sleeve page), not run together with "·". */
  spaced?: boolean;
  className?: string;
}

/** A dialog's key hints in a line of small mono text: "↑ ↓ choose · ↵ open · Esc close". */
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
