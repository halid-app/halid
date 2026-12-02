import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { SelectionMarker } from '../../ui';

interface LibraryRowProps {
  /** Its element id: the list's aria-activedescendant while it's chosen. */
  id: string;
  selected: boolean;
  component: string;
  onClick: () => void;
  onDoubleClick: () => void;
  /** Its grid's columns, when more than the marker and the name (a badge at the end). */
  className?: string;
  /** Each a cell of the row's grid. */
  children: ReactNode;
}

export function LibraryRow({ id, selected, component, onClick, onDoubleClick, className, children }: LibraryRowProps) {
  return (
    <div
      id={id}
      role="option"
      aria-selected={selected}
      tabIndex={-1}
      data-component={component}
      onClick={onClick}
      onDoubleClick={onDoubleClick}
      className={cn(
        'grid cursor-pointer grid-cols-[--spacing(3)_minmax(0,1fr)] gap-x-2.5 gap-y-1 py-2.5 pr-4.5 pl-2.5 hover:bg-row-hover',
        className,
        selected && 'bg-press hover:bg-press',
      )}
    >
      <SelectionMarker on={selected} className="row-span-3 text-caption" />
      {children}
    </div>
  );
}
