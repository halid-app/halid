import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';

interface CompletionListProps<T> {
  /** Its data-component: Suggestions, TokenCompletion. */
  component: string;
  items: readonly T[];
  /** The one ↑ ↓ chose. */
  hi: number;
  itemKey: (item: T) => string;
  /** A click takes an item, as ↵ does. */
  onTake: (item: T) => void;
  /** Where it sits under its field. */
  className?: string;
  /** An item's cells, after the ▸. */
  children: (item: T) => ReactNode;
}

/**
 * The list under a text field that completes what's typed (a camera's
 * earlier values, the file name's tokens): ↑ ↓ choose, ↵ or a click takes
 * one, and the field keeps its focus.
 */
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
          className={cn('flex h-[26px] items-center gap-2 px-2 text-left', i === hi ? 'bg-selected' : 'hover:bg-hover')}
        >
          <span className="w-2 font-mono text-[10px] text-accent">{i === hi ? '▸' : ''}</span>
          {children(item)}
        </button>
      ))}
    </div>
  );
}
