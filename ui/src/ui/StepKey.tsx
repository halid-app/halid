import type { LabControl } from '../backend/contract.gen';
import { cn } from '../lib/cn';
import { ColourHint } from './ColourHint';

interface StepKeyProps {
  k: LabControl;
  up: boolean;
  /** The more-of end (darker, more contrast, more cyan …), or the other. */
  more: boolean;
  cap: string;
  /** An inactive step on B&W. */
  off?: boolean;
  title?: string;
  onClick?: () => void;
}

/** A correction key as Edit's Lab tab draws it: which way it moves the picture, + or −, and its key; a button when it steps. */
export function StepKey({ k, up, more, cap, off, title, onClick }: StepKeyProps) {
  const className = cn(
    'flex h-step-button w-full max-w-19 items-center justify-center gap-1.5 rounded-control border border-b-2 border-line-strong bg-raised',
    off ? 'text-cap-inactive' : 'text-cap',
    onClick && 'hover:border-fg-faint hover:bg-hover active:translate-y-px active:border-b',
  );
  const inner = (
    <>
      <ColourHint k={k} more={more} hidden={off} />
      <span className="font-mono text-body leading-none font-semibold">{up ? '+' : '−'}</span>
      <span className="font-mono text-micro leading-none font-medium text-fg-muted">{cap}</span>
    </>
  );
  return onClick ? (
    <button type="button" title={title} onClick={onClick} className={className}>
      {inner}
    </button>
  ) : (
    <span data-component="StepKey" title={title} className={className}>
      {inner}
    </span>
  );
}
