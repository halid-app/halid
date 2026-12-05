import { cva, type VariantProps } from 'class-variance-authority';
import { cn } from '../lib/cn';

const option = cva('rounded-badge border-0', {
  variants: {
    size: {
      xs: 'h-5 px-2.25 text-caption',
      sm: 'h-5 px-2 text-meta',
      md: 'h-5.5 px-2.5 text-meta',
      lg: 'h-6 px-2.5 text-small',
    },
  },
  defaultVariants: { size: 'md' },
});

export interface SegmentedOption<T extends string> {
  value: T;
  label: string;
  /** Shown but not offered (struck through): why not. */
  why?: string;
}

/** One Tab stop either way, never one per option (FR-KEY-10). */
type Stop =
  /** A control (controls/): focusable as one, with the `controls` scope's keys. */
  | { control: { id: string; disabled?: boolean }; keyed?: never }
  /** Switched by keys of its own (the export dialog's scope, the import's Format): not focusable itself. */
  | { keyed: true; control?: never };

type SegmentedProps<T extends string> = VariantProps<typeof option> &
  Stop & {
    options: readonly SegmentedOption<T>[];
    value: T;
    onChange: (v: T) => void;
    /** Filters: a selected non-default value is shown in the accent. */
    accentSelected?: (v: T) => boolean;
    optionClassName?: string;
    className?: string;
    'aria-label'?: string;
  };

export function Segmented<T extends string>({
  options,
  value,
  onChange,
  size,
  accentSelected,
  optionClassName,
  className,
  'aria-label': ariaLabel,
  control,
}: SegmentedProps<T>) {
  return (
    <div
      data-component="Segmented"
      role="group"
      aria-label={ariaLabel}
      {...(control && {
        'data-ctl': control.id,
        'data-key-scope': 'controls',
        tabIndex: control.disabled ? -1 : 0,
        'aria-disabled': control.disabled,
      })}
      className={cn('flex gap-0.5 rounded-control border border-line p-0.5', control && 'focus:focus-ring', className)}
    >
      {options.map((o) => {
        const on = o.value === value;
        return (
          <button
            key={o.value}
            type="button"
            aria-pressed={on}
            aria-disabled={o.why ? true : undefined}
            title={o.why}
            tabIndex={-1}
            disabled={control?.disabled}
            onClick={() => onChange(o.value)}
            className={cn(
              option({ size }),
              on ? 'bg-selected' : 'bg-transparent',
              on ? (accentSelected?.(o.value) ? 'text-accent' : 'text-fg') : 'text-fg-tertiary',
              o.why && 'text-fg-faint line-through',
              optionClassName,
            )}
          >
            {o.label}
          </button>
        );
      })}
    </div>
  );
}
