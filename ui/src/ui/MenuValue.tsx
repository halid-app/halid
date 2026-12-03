import { cn } from '../lib/cn';

interface MenuValueProps<T extends string> {
  /** Its name for the menu. */
  label: string;
  title?: string;
  value: T;
  options: readonly { value: T; label: string }[];
  onChange: (value: T) => void;
  /** -1 for a menu its key already works: not a Tab stop (SPEC FR-KEY-10). */
  tabIndex?: number;
  className?: string;
}

/** A setting's value that opens its choices: the value and ▾, no box; the system's menu lists them. */
export function MenuValue<T extends string>({
  label,
  title,
  value,
  options,
  onChange,
  tabIndex,
  className,
}: MenuValueProps<T>) {
  return (
    <span
      className={cn('relative flex items-center gap-1.5 text-fg has-focus-visible:focus-ring', className)}
      data-component="MenuValue"
    >
      {options.find((o) => o.value === value)?.label ?? value}
      <span aria-hidden className="font-mono text-caption text-fg-muted">
        ▾
      </span>
      {/* Over the value, unseen: the value and ▾ hug their text, and a click anywhere on them opens the menu. */}
      <select
        aria-label={label}
        title={title}
        tabIndex={tabIndex}
        value={value}
        onChange={(e) => {
          const chosen = options.find((o) => o.value === e.target.value);
          if (chosen) onChange(chosen.value);
        }}
        className="absolute inset-0 cursor-pointer opacity-0"
      >
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    </span>
  );
}
