import type { ReactNode } from 'react';
import type { KeyHint } from '../keys/hints';
import { cn } from '../lib/cn';
import { KeyCap } from './KeyCap';

interface KeyHintLineProps {
  /** Help's hint (`helpHint`), first: the rest are the page's. */
  help: KeyHint;
  hints: KeyHint[];
  /** "SCANS" / "EDITING" on the roll page. */
  mode?: string;
  /** Render every hint as a button, even those without an action: clicked, never a Tab stop, as its key is on it (SPEC FR-KEY-10). */
  buttons?: boolean;
  /** The app's status at the line's end: the last message, the exports. */
  status: ReactNode;
  className?: string;
}

export function KeyHintLine({ help, hints, mode, buttons = false, status, className }: KeyHintLineProps) {
  return (
    <div
      data-component="KeyHintLine"
      className={cn(
        'flex h-hint-line flex-none items-center gap-4 overflow-hidden border-t border-line-subtle px-6 whitespace-nowrap',
        className,
      )}
    >
      {mode && (
        <span className="flex-none pr-1 font-mono text-badge font-semibold tracking-[.12em] text-fg-muted">{mode}</span>
      )}
      {/* Never dropped: a narrow window loses the page's hints first. */}
      <button
        type="button"
        tabIndex={-1}
        title="Help"
        data-part="help"
        onClick={help.onClick}
        className="flex h-6 flex-none cursor-pointer items-center gap-1.5 rounded-control px-1.5 text-meta text-fg-tertiary hover:bg-row-hover hover:text-fg"
      >
        <KeyCap>{help.k}</KeyCap>
        {help.t}
      </button>
      {/* A narrow window drops hints from the end, whole: what doesn't fit wraps out of sight. */}
      <div className="flex h-6 min-w-0 flex-wrap items-center gap-x-4 gap-y-2 overflow-hidden">
        {hints.map((h) =>
          buttons ? (
            <button
              key={h.k + h.t}
              type="button"
              tabIndex={-1}
              title={h.t}
              onClick={h.onClick}
              className={cn(
                'flex h-6 items-center gap-1.5 rounded-control px-1.5 text-meta hover:bg-row-hover hover:text-fg',
                h.strong ? 'text-fg-secondary' : 'text-fg-tertiary',
                h.onClick ? 'cursor-pointer' : 'cursor-default',
              )}
            >
              <KeyCap>{h.k}</KeyCap>
              {h.t}
            </button>
          ) : (
            <span
              key={h.k + h.t}
              className={cn('flex items-center gap-1.5 text-meta', h.strong ? 'text-fg-secondary' : 'text-fg-tertiary')}
            >
              <KeyCap>{h.k}</KeyCap>
              {h.t}
            </span>
          ),
        )}
      </div>
      {status}
    </div>
  );
}
