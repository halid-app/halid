import type { ReactNode } from 'react';
import { cn } from '../lib/cn';

interface CompletionListProps<T> {
  /** Its data-component. */
  component: string;
  items: readonly T[];
  hi: number;
  itemKey: (item: T) => string;
  onTake: (item: T) => void;
  className?: string;
  children: (item: T) => ReactNode;
}

export function CompletionList<T>({
  component,
  items,
  hi,
  itemKey,
  onTake,
  className,
  children,
}: CompletionListProps<T>) {
  return (
    <div
      data-component={component}
      role="listbox"
      className={cn(
        'absolute inset-x-0 z-10 flex flex-col rounded-control border border-line-strong bg-raised py-1 shadow-lg',
        className,
      )}
    >
      {items.map((item, i) => (
        <button
          key={itemKey(item)}
          type="button"
          role="option"
          aria-selected={i === hi}
          tabIndex={-1}
          // The field keeps its focus.
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => onTake(item)}
          className={cn('flex h-6.5 items-center gap-2 px-2 text-left', i === hi ? 'bg-selected' : 'hover:bg-hover')}
        >
          <span className="w-2 font-mono text-micro text-accent">{i === hi ? '▸' : ''}</span>
          {children(item)}
        </button>
      ))}
    </div>
  );
}
