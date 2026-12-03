import type { LabControl } from '../backend/contract.gen';
import { cn } from '../lib/cn';
import { ColourHint } from './ColourHint';

/** Edit's buttons lead with + or −, their key a hint; Preferences' keys lead with the key. */
const FACES = {
  sign: { sign: 'text-body font-semibold', cap: 'text-micro font-medium text-fg-tertiary', off: 'text-fg-muted' },
  key: { sign: 'text-body font-medium text-fg-tertiary', cap: 'text-body font-semibold', off: '' },
} as const;

interface StepKeyProps {
  k: LabControl;
  up: boolean;
  /** The more-of end (darker, more contrast, more cyan …), or the other. */
  more: boolean;
  cap: string;
  lead?: keyof typeof FACES;
  /** An inactive step on B&W. */
  off?: boolean;
  /** The user's key, not the preset's: a value off its default. */
  changed?: boolean;
  title?: string;
  onClick?: () => void;
  /** Its `data-ctl`: one of Edit's sidebar's controls, with their keys (commands/controls.ts). */
  control?: string;
}

/** A correction key as Edit's Lab tab draws it: which way it moves the picture, + or −, and its key; a button when it steps. */
export function StepKey({ k, up, more, cap, lead = 'sign', off, changed, title, onClick, control }: StepKeyProps) {
  const face = FACES[lead];
  const className = cn(
    'flex h-step-button w-full max-w-19 items-center justify-center gap-1.5 rounded-control border border-b-2 border-line-strong bg-raised',
    off ? 'text-cap-inactive' : 'text-cap',
    onClick && 'hover:border-fg-faint hover:bg-hover active:translate-y-px active:border-b',
  );
  const inner = (
    <>
      <ColourHint k={k} more={more} hidden={off} />
      <span className={cn('font-mono leading-none', face.sign)}>{up ? '+' : '−'}</span>
      <span className={cn('font-mono leading-none', face.cap, off && face.off, changed && 'text-accent')}>{cap}</span>
    </>
  );
  return onClick ? (
    <button
      type="button"
      title={title}
      onClick={onClick}
      data-ctl={control}
      data-key-scope={control && 'controls'}
      className={className}
    >
      {inner}
    </button>
  ) : (
    <span data-component="StepKey" title={title} className={className}>
      {inner}
    </span>
  );
}
