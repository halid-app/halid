import { act, resolveHints, type KeyHint } from '../../keys/hints';
import { cn } from '../../lib/cn';
import { KeyCap } from '../atoms';

/** Help (F1, FR-HELP-03), first on every hint line, so it's found: the rest are the page's. */
const help = () => resolveHints([act('help.open', 'help')], ['global'])[0];

interface KeyHintLineProps {
  hints: KeyHint[];
  /** "SCANS" / "EDITING" on the roll page. */
  mode?: string;
  /** Render every hint as a button, even those without an action. */
  buttons?: boolean;
  className?: string;
}

export function KeyHintLine({ hints, mode, buttons = false, className }: KeyHintLineProps) {
  const h = help();
  return (
    <div
      data-component="KeyHintLine"
      className={cn(
        'flex h-hint-line flex-none items-center gap-4 overflow-hidden border-t border-line-subtle px-6 whitespace-nowrap',
        className,
      )}
    >
      {mode && (
        <span className="flex-none pr-1 font-mono text-badge font-semibold tracking-[.12em] text-fg-faint">{mode}</span>
      )}
      {/* Never dropped: a narrow window loses the page's hints first. */}
      <button
        type="button"
        title="Help"
        data-part="help"
        onClick={h.onClick}
        className="flex h-6 flex-none cursor-pointer items-center gap-1.5 rounded-control px-1.5 text-[11.5px] text-fg-tertiary hover:bg-row-hover hover:text-fg"
      >
        <KeyCap>{h.k}</KeyCap>
        {h.t}
      </button>
      {/* A narrow window drops hints from the end, whole: what doesn't fit wraps out of sight. */}
      <div className="flex h-6 min-w-0 flex-1 flex-wrap items-center gap-x-4 gap-y-2 overflow-hidden">
        {hints.map((h) =>
          buttons ? (
            <button
              key={h.k + h.t}
              type="button"
              title={h.t}
              onClick={h.onClick}
              className={cn(
                'flex h-6 items-center gap-1.5 rounded-control px-1.5 text-[11.5px] text-fg-tertiary hover:bg-row-hover hover:text-fg',
                h.onClick ? 'cursor-pointer' : 'cursor-default',
              )}
            >
              <KeyCap>{h.k}</KeyCap>
              {h.t}
            </button>
          ) : (
            <span key={h.k + h.t} className="flex items-center gap-1.5 text-[11.5px] text-fg-tertiary">
              <KeyCap>{h.k}</KeyCap>
              {h.t}
            </span>
          ),
        )}
      </div>
    </div>
  );
}
