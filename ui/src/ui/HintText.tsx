import type { KeyHint } from '../keys/hints';
import { cn } from '../lib/cn';

interface HintTextProps {
  /** Resolved (`resolveHints`) in the scopes live while they show. */
  hints: readonly KeyHint[];
  /** A gap apart, not run together with "·". */
  spaced?: boolean;
  className?: string;
}

/** One line: a narrow one drops hints from the end, whole, as they wrap out of sight. */
export function HintText({ hints, spaced = false, className }: HintTextProps) {
  return (
    <div data-component="HintText" className={cn('flex min-w-0 items-center font-mono text-hint', className)}>
      <div className={cn('flex h-lh min-w-0 flex-wrap overflow-hidden', spaced && 'gap-x-4')}>
        {hints.map((h, i) => (
          // The separator goes with the hint after it, so none is left at the end.
          <span key={h.t} className="whitespace-pre">
            {!spaced && i > 0 && ' · '}
            {h.k} {h.t}
          </span>
        ))}
      </div>
    </div>
  );
}
