import { useLayoutEffect, useRef, type ReactNode } from 'react';
import { cn } from '../lib/cn';
import { RadioDot } from './Text';

interface RadioCardText {
  title: ReactNode;
  sub?: ReactNode;
  titleClassName?: string;
  picture?: ReactNode;
  /** Shown but not offered: its sub says why. */
  disabled?: boolean;
}

interface RadioCardProps extends RadioCardText {
  selected: boolean;
  /** The group's one Tab stop. */
  tabStop: boolean;
  onSelect: () => void;
  /** `stacked`: title over sub; `inline`: side by side. */
  layout?: 'stacked' | 'inline';
}

function RadioCard({
  selected,
  tabStop,
  onSelect,
  title,
  sub,
  layout = 'stacked',
  titleClassName,
  picture,
  disabled,
}: RadioCardProps) {
  const ref = useRef<HTMLButtonElement>(null);
  // Focus follows the choice within its group, as a radio group's does.
  useLayoutEffect(() => {
    const el = ref.current;
    const at = document.activeElement;
    if (selected && el && at !== el && at?.getAttribute('role') === 'radio' && at.parentElement === el.parentElement)
      el.focus();
  }, [selected]);
  const stacked = layout === 'stacked';
  const text = (
    <>
      <RadioDot on={selected} className={stacked ? 'mt-0.5' : undefined} />
      {stacked ? (
        <span className="flex flex-col gap-1">
          <span className={cn('text-subheading font-medium', titleClassName)}>{title}</span>
          {sub && <span className="text-control leading-normal whitespace-normal text-fg-secondary">{sub}</span>}
        </span>
      ) : (
        <>
          <span className={cn('min-w-0 truncate text-body', titleClassName)}>{title}</span>
          {/* It wraps rather than run past the card: a file's name can be long. */}
          {sub && <span className="min-w-0 flex-1 text-small whitespace-normal text-fg-tertiary">{sub}</span>}
        </>
      )}
    </>
  );
  const row = cn('flex gap-3.5', stacked ? 'items-start' : 'items-center');
  return (
    <button
      ref={ref}
      type="button"
      role="radio"
      aria-checked={selected}
      tabIndex={tabStop ? 0 : -1}
      disabled={disabled}
      onClick={onSelect}
      className={cn(
        'flex rounded-control border text-left text-fg disabled:text-fg-muted',
        picture ? 'flex-col gap-3 p-3 pb-4' : [row, stacked ? 'p-4' : 'px-4 py-3'],
        selected ? 'border-line-emphasis bg-raised' : 'border-line bg-transparent',
      )}
    >
      {picture ? (
        <>
          {picture}
          <span className={cn(row, 'px-1')}>{text}</span>
        </>
      ) : (
        text
      )}
    </button>
  );
}

interface RadioOption<T> extends RadioCardText {
  value: T;
}

interface RadioCardsProps<T> {
  options: readonly RadioOption<T>[];
  value: T | null;
  onChange: (v: T) => void;
  layout?: RadioCardProps['layout'];
  /** Moved by keys of its own (the import's arrows): one Tab stop, the card chosen. */
  keyed?: boolean;
}

/** The group around them is the caller's, with its heading. */
export function RadioCards<T>({ options, value, onChange, layout, keyed = false }: RadioCardsProps<T>) {
  const stop = options.some((o) => o.value === value) ? value : options[0]?.value;
  return options.map((o) => (
    <RadioCard
      key={String(o.value)}
      layout={layout}
      selected={o.value === value}
      tabStop={!keyed || o.value === stop}
      onSelect={() => onChange(o.value)}
      title={o.title}
      sub={o.sub}
      titleClassName={o.titleClassName}
      picture={o.picture}
      disabled={o.disabled}
    />
  ));
}
