import type { ReactNode } from 'react';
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

/** Shot-date start–end fields with the calendar popover (handoff: Date picker). */
export function DateRangeField({ target, from, to, single = false, onFrom, onTo, children }: DateRangeFieldProps) {
  const dp = useApp((s) => s.dp);
  const { dpOpen, dpClose } = useApp.getState();
  const open = dp && dp.t === target ? dp : null;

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
      autoComplete="off"
      placeholder={placeholder}
      className="h-[30px] w-28 border-0 bg-transparent px-2.5 font-mono text-[12.5px] text-fg outline-none focus:text-accent"
    />
  );

  return (
    <div
      data-component="DateRangeField"
      data-key-scope="dateField"
      className="relative flex flex-wrap items-center gap-2.5"
    >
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
