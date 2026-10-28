import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { RadioDot } from '../atoms';

/** What a card says. */
interface RadioCardText {
  title: ReactNode;
  sub?: ReactNode;
  titleClassName?: string;
}

interface RadioCardProps extends RadioCardText {
  selected: boolean;
  onSelect: () => void;
  /** `stacked`: title over sub (import roll choice); `inline`: side by side (flat-field). */
  layout?: 'stacked' | 'inline';
}

function RadioCard({ selected, onSelect, title, sub, layout = 'stacked', titleClassName }: RadioCardProps) {
  const stacked = layout === 'stacked';
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      onClick={onSelect}
      className={cn(
        'flex gap-3.5 rounded-control border text-left text-fg',
        stacked ? 'items-start p-4' : 'items-center px-4 py-3',
        selected ? 'border-line-emphasis bg-raised' : 'border-selected bg-transparent',
      )}
    >
      <RadioDot on={selected} className={stacked ? 'mt-0.5' : undefined} />
      {stacked ? (
        <span className="flex flex-col gap-1">
          <span className={cn('text-[14px] font-medium', titleClassName)}>{title}</span>
          {sub && <span className="text-[12.5px] leading-normal text-fg-secondary">{sub}</span>}
        </span>
      ) : (
        <>
          <span className={cn('text-body', titleClassName)}>{title}</span>
          {sub && <span className="text-small text-fg-tertiary">{sub}</span>}
        </>
      )}
    </button>
  );
}

/** One of a radio group's options, and what its card says. */
interface RadioOption<T> extends RadioCardText {
  value: T;
}

interface RadioCardsProps<T> {
  options: readonly RadioOption<T>[];
  /** The option chosen: none, while nothing is. */
  value: T | null;
  onChange: (v: T) => void;
  layout?: RadioCardProps['layout'];
}

/** A radio group's cards, one per option, in their order. The group around them is the caller's, with its heading. */
export function RadioCards<T>({ options, value, onChange, layout }: RadioCardsProps<T>) {
  return options.map((o) => (
    <RadioCard
      key={String(o.value)}
      layout={layout}
      selected={o.value === value}
      onSelect={() => onChange(o.value)}
      title={o.title}
      sub={o.sub}
      titleClassName={o.titleClassName}
    />
  ));
}
