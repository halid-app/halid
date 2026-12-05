import type { ReactNode } from 'react';
import type { KeyHint } from '../keys/hints';
import { cn } from '../lib/cn';
import { KeyCap } from './KeyCap';
import { CapsLabel } from './Text';

interface KeyHintLineProps {
  /** Help's hint (`helpHint`), first: the rest are the page's. */
  help: KeyHint;
  hints: KeyHint[];
  /** "SCANS" / "EDITING" on the roll page. */
  mode?: string;
  /** The app's status at the line's end: the last message, the exports. */
  status: ReactNode;
  className?: string;
}

export function KeyHintLine({ help, hints, mode, status, className }: KeyHintLineProps) {
  return (
    <div
      data-component="KeyHintLine"
      className={cn(
        'flex h-hint-line flex-none items-center gap-1.5 overflow-hidden border-t border-line-subtle px-4.5 whitespace-nowrap',
        className,
      )}
    >
      {mode && (
        <CapsLabel as="span" className="flex-none pr-1">
          {mode}
        </CapsLabel>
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
        {hints.map((h) => (
          // Clicked, never a Tab stop, as its key is on it (SPEC FR-KEY-10).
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
        ))}
      </div>
      {status}
    </div>
  );
}
