import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { SelectionMarker } from '../atoms';

interface LibraryRowProps {
  /** Its element id: the list's aria-activedescendant while it's chosen. */
  id: string;
  selected: boolean;
  /** Its data-component: SetupRow, NamedRow. */
  component: string;
  onClick: () => void;
  onDoubleClick: () => void;
  /** Its grid's columns, when more than the marker and the name (a badge at the end). */
  className?: string;
  /** Its name, then a line or two about it, each a cell of the row's grid. */
  children: ReactNode;
}

/** A row of a library's list (scan setups, recipes, export presets): ▸ while chosen, then what it is. */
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
        'grid cursor-pointer grid-cols-[12px_minmax(0,1fr)] gap-x-2.5 gap-y-1 py-2.5 pr-[18px] pl-2.5 hover:bg-row-hover',
        className,
        selected && 'bg-press hover:bg-press',
      )}
    >
      <SelectionMarker on={selected} className="row-span-3 text-[11px]" />
      {children}
    </div>
  );
}
