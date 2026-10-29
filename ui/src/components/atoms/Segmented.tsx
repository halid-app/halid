import { cva, type VariantProps } from 'class-variance-authority';
import { cn } from '../../lib/cn';

const option = cva('rounded-[2px] border-0', {
  variants: {
    size: {
      /** Header switches (Review/Edit, layout, surround). */
      xs: 'h-5 px-[9px] text-[11px]',
      /** Filter bar. */
      sm: 'h-5 px-2 text-[11.5px]',
      /** Library view switch, Edit tab controls. */
      md: 'h-[22px] px-2.5 text-[11.5px]',
      /** Forms. */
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

interface SegmentedProps<T extends string> extends VariantProps<typeof option> {
  options: readonly SegmentedOption<T>[];
  value: T;
  onChange: (v: T) => void;
  /** Filters: a selected non-default value is shown in the accent. */
  accentSelected?: (v: T) => boolean;
  optionClassName?: string;
  className?: string;
  'aria-label'?: string;
  /**
   * A setting's control (Edit's sidebar, Preferences): focusable as one,
   * with the keys of the key map's `controls` scope; its options aren't
   * Tab stops.
   */
  control?: { id: string; disabled?: boolean };
  /** Switched by a key of its own (the export dialog's scope): its options aren't Tab stops either. */
  keyed?: boolean;
}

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
  keyed = false,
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
            tabIndex={control || keyed ? -1 : undefined}
            disabled={control?.disabled}
            onClick={() => onChange(o.value)}
            className={cn(
              option({ size }),
              on ? 'bg-selected' : 'bg-transparent',
              on ? (accentSelected?.(o.value) ? 'text-accent' : 'text-fg') : 'text-fg-muted',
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
