import type { ReactNode, Ref } from 'react';
import { cn } from '../lib/cn';

interface ReadoutProps {
  /** The header's one line, or the bar's taller values: every value in a row is as high, so the labels line up. */
  size?: 'header' | 'bar';
  label: ReactNode;
  /** The key that changes it, from the key map. */
  keyName?: string;
  title?: string;
  part?: string;
  className?: string;
  /** The value's row: its layout, its type. */
  valueClassName?: string;
  valueRef?: Ref<HTMLDivElement>;
  /** A switch: the whole field is its button, as its key runs the same command, and no Tab stop. */
  onClick?: () => void;
  /** A switch that is on. */
  pressed?: boolean;
  children: ReactNode;
}

/** A field of a page's header or bar, as on a scanner's status panel: a small label over its value, space around it. */
export function Readout({
  size = 'header',
  label,
  keyName,
  title,
  part,
  className,
  valueClassName,
  valueRef,
  onClick,
  pressed,
  children,
}: ReadoutProps) {
  const Field = onClick ? 'button' : 'div';
  return (
    <Field
      {...(onClick && { type: 'button' as const, tabIndex: -1, onClick, 'aria-pressed': pressed })}
      data-part={part}
      title={title}
      className={cn(
        'flex h-full min-w-0 flex-none flex-col justify-center gap-1.5 px-3 text-left',
        onClick && 'cursor-pointer text-fg hover:bg-row-hover focus-visible:focus-ring',
        className,
      )}
    >
      <span className="flex h-3.5 min-w-0 items-center gap-1.5 font-mono text-micro leading-none font-semibold tracking-[.12em] whitespace-nowrap text-fg-muted uppercase">
        {label}
        {keyName && <span className="text-fg-tertiary normal-case">{keyName}</span>}
      </span>
      <div
        ref={valueRef}
        className={cn(
          'flex min-w-0 items-center gap-2 leading-4 whitespace-nowrap',
          size === 'header' ? 'h-4.5' : 'h-9',
          valueClassName,
        )}
      >
        {children}
      </div>
    </Field>
  );
}
