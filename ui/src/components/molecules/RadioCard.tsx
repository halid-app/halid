import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { RadioDot } from '../atoms';

interface RadioCardProps {
  selected: boolean;
  onSelect: () => void;
  title: ReactNode;
  sub?: ReactNode;
  /** `stacked`: title over sub (import roll choice); `inline`: side by side (flat-field). */
  layout?: 'stacked' | 'inline';
  titleClassName?: string;
}

export function RadioCard({ selected, onSelect, title, sub, layout = 'stacked', titleClassName }: RadioCardProps) {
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
