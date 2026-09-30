import type { KeyboardEvent, ReactNode } from 'react';
import { parseDay } from '../../domain/dates';
import { useApp, type DateField, type DateTarget } from '../../store/app';
import { IDS } from '../../store/dom';
import { DatePicker } from './DatePicker';

interface DateRangeFieldProps {
  target: DateTarget;
  from: string;
  to: string;
  single?: boolean;
  onFrom: (v: string) => void;
  onTo: (v: string) => void;
  /** Extra controls after the field (Single day/Range switch, Clear, "Optional"). */
  children?: ReactNode;
}

const MOVES: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [-7, 0],
  ArrowDown: [7, 0],
  PageUp: [0, -1],
  PageDown: [0, 1],
};

/** Shot-date start–end fields with the calendar popover (handoff: Date picker). */
export function DateRangeField({ target, from, to, single = false, onFrom, onTo, children }: DateRangeFieldProps) {
  const dp = useApp((s) => s.dp);
  const { dpOpen, dpClose, dpMove, dpPick } = useApp.getState();
  const open = dp && dp.t === target ? dp : null;

  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    const cur = useApp.getState().dp;
    if (!cur) return;
    const mv = MOVES[e.key];
    if (mv) {
      e.preventDefault();
      dpMove(mv[0], mv[1]);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      dpPick(cur.hi);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      dpClose();
      e.currentTarget.blur();
    } else if (e.key === 'Tab') dpClose();
  };
  // Close unless focus moved to the other date field.
  const onBlur = () =>
    setTimeout(() => {
      const id = document.activeElement?.id ?? '';
      if (!/^(roll|imp)-(from|to)$/.test(id)) dpClose();
    }, 0);

  const input = (field: DateField, value: string, onChange: (v: string) => void, placeholder: string) => (
    <input
      id={IDS.dateInput(target, field)}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      onFocus={() => dpOpen(target, field)}
      onClick={() => dpOpen(target, field)}
      onBlur={onBlur}
      onKeyDown={onKeyDown}
      autoComplete="off"
      placeholder={placeholder}
      className="h-[30px] w-28 border-0 bg-transparent px-2.5 font-mono text-[12.5px] text-fg outline-none focus:text-accent"
    />
  );

  return (
    <div data-component="DateRangeField" className="relative flex flex-wrap items-center gap-2.5">
      <div className="flex h-8 items-center rounded-control border border-line bg-field">
        {input('from', from, onFrom, 'Start date')}
        {!single && (
          <>
            <span className="text-fg-faint">–</span>
            {input('to', to, onTo, 'End date')}
          </>
        )}
      </div>
      {children}
      {open && <DatePicker dp={open} from={parseDay(from)} to={single ? null : parseDay(to)} single={single} />}
    </div>
  );
}
