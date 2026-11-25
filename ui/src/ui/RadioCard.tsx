import type { ReactNode } from 'react';
import { cn } from '../lib/cn';
import { RadioDot } from './Text';

interface RadioCardText {
  title: ReactNode;
  sub?: ReactNode;
  titleClassName?: string;
  picture?: ReactNode;
}

interface RadioCardProps extends RadioCardText {
  selected: boolean;
  onSelect: () => void;
  /** `stacked`: title over sub; `inline`: side by side. */
  layout?: 'stacked' | 'inline';
}

function RadioCard({ selected, onSelect, title, sub, layout = 'stacked', titleClassName, picture }: RadioCardProps) {
  const stacked = layout === 'stacked';
  const text = (
    <>
      <RadioDot on={selected} className={stacked ? 'mt-0.5' : undefined} />
      {stacked ? (
        <span className="flex flex-col gap-1">
          <span className={cn('text-subheading font-medium', titleClassName)}>{title}</span>
          {sub && <span className="text-control leading-normal text-fg-secondary">{sub}</span>}
        </span>
      ) : (
        <>
          <span className={cn('text-body', titleClassName)}>{title}</span>
          {sub && <span className="text-small text-fg-tertiary">{sub}</span>}
        </>
      )}
    </>
  );
  const row = cn('flex gap-3.5', stacked ? 'items-start' : 'items-center');
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      onClick={onSelect}
      className={cn(
        'flex rounded-control border text-left text-fg',
        picture ? 'flex-col gap-3 p-3 pb-4' : [row, stacked ? 'p-4' : 'px-4 py-3'],
        selected ? 'border-line-emphasis bg-raised' : 'border-selected bg-transparent',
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
}

/** The group around them is the caller's, with its heading. */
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
      picture={o.picture}
    />
  ));
}
