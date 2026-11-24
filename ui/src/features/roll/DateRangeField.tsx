import type { ReactNode } from 'react';
import { parseDay } from '../../domain/dates';
import { useDraft } from '../../hooks/useDraft';
import { useApp } from '../../store/app';
import type { DateField, PickerTarget } from '../../store/pickers';
import { IDS } from '../../store/dom';
import { DatePicker } from './DatePicker';

interface DateInputProps {
  target: PickerTarget;
  field: DateField;
  value: string;
  onChange: (v: string) => void;
  onBlur: () => void;
  placeholder: string;
}

/** One date, typed as "12 Aug 2026"; focusing it opens the calendar. */
function DateInput({ target, field, value, onChange, onBlur, placeholder }: DateInputProps) {
  const { dpOpen } = useApp.getState();
  const draft = useDraft(value, onChange).field;
  return (
    <input
      id={IDS.dateInput(target, field)}
      value={draft.value}
      onChange={draft.onChange}
      onFocus={() => dpOpen(target, field)}
      onClick={() => dpOpen(target, field)}
      onBlur={() => {
        draft.onBlur();
        onBlur();
      }}
      autoComplete="off"
      placeholder={placeholder}
      className="h-[30px] w-28 border-0 bg-transparent px-2.5 font-mono text-[12.5px] text-fg outline-none focus:text-accent"
    />
  );
}

interface DateRangeFieldProps {
  target: PickerTarget;
  from: string;
  to: string;
  single?: boolean;
  onFrom: (v: string) => void;
  onTo: (v: string) => void;
  /** Extra controls after the field (Single day/Range switch, Clear, "Optional"). */
  children?: ReactNode;
}

/** Shot-date start–end fields with the calendar popover. */
export function DateRangeField({ target, from, to, single = false, onFrom, onTo, children }: DateRangeFieldProps) {
  const dp = useApp((s) => s.dp);
  const { dpClose } = useApp.getState();
  const open = dp && dp.target === target ? dp : null;

  // Close unless focus moved to the other date field.
  const onBlur = () =>
    setTimeout(() => {
      const id = document.activeElement?.id;
      if (id !== IDS.dateInput(target, 'from') && id !== IDS.dateInput(target, 'to')) dpClose();
    }, 0);

  const input = (field: DateField, value: string, onChange: (v: string) => void, placeholder: string) => (
    <DateInput
      target={target}
      field={field}
      value={value}
      onChange={onChange}
      onBlur={onBlur}
      placeholder={placeholder}
    />
  );

  return (
    <div
      data-component="DateRangeField"
      // Its keys move the calendar's cursor while the calendar is open, and are the field's otherwise.
      data-key-scope={open ? 'dateField' : undefined}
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
