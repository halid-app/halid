import { resolveHints, type HintSpec } from '../../keys/hints';
import type { Scope } from '../../keys/scopes';
import { cn } from '../../lib/cn';

interface HintTextProps {
  hints: readonly HintSpec[];
  /** Where their keys are looked up: the scopes live while they show. */
  scopes: readonly Scope[];
  /** Each hint on its own, a gap apart (the queue, the palette, the sleeve page), not run together with "·". */
  spaced?: boolean;
  className?: string;
}

/** A dialog's key hints in a line of small mono text: "↑ ↓ choose · ↵ open · Esc close". */
export function HintText({ hints, scopes, spaced = false, className }: HintTextProps) {
  const resolved = resolveHints(hints, scopes);
  return spaced ? (
    <div className={cn('flex gap-4 font-mono text-[10.5px]', className)}>
      {resolved.map((h) => (
        <span key={h.t}>
          {h.k} {h.t}
        </span>
      ))}
    </div>
  ) : (
    <span className={cn('font-mono text-[10.5px]', className)}>{resolved.map((h) => `${h.k} ${h.t}`).join(' · ')}</span>
  );
}
