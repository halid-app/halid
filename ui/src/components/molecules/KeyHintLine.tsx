import { cn } from '../../lib/cn';
import { KeyCap } from '../atoms';

export interface KeyHint {
  k: string;
  t: string;
  /** Clickable hints double as the toolbar (no separate Skip/Accept buttons). */
  onClick?: () => void;
}

interface KeyHintLineProps {
  hints: KeyHint[];
  /** "SCANS" / "EDITING" on the roll page. */
  mode?: string;
  /** Render every hint as a button, even those without an action. */
  buttons?: boolean;
  className?: string;
}

export function KeyHintLine({ hints, mode, buttons = false, className }: KeyHintLineProps) {
  return (
    <div
      data-component="KeyHintLine"
      className={cn(
        'flex h-hint-line flex-none items-center gap-4 overflow-hidden border-t border-line-subtle px-6 whitespace-nowrap',
        className,
      )}
    >
      {mode && <span className="pr-1 font-mono text-badge font-semibold tracking-[.12em] text-fg-faint">{mode}</span>}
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
  );
}
