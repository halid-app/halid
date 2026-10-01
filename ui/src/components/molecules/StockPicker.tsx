import type { Stock } from '../../backend/contract.gen';
import { PROCESS_LABELS, pickerStocks, stockText } from '../../domain/stocks';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { Badge, TextField } from '../atoms';

interface StockPickerProps {
  target: 'roll' | 'import';
  stock: Stock | null;
  maxHeight?: number;
}

/** Type-ahead film-stock catalogue plus custom stocks (FR-LIB-03). */
export function StockPicker({ target, stock, maxHeight = 320 }: StockPickerProps) {
  const picker = useApp((s) => s.stock);
  // Custom stocks saved since the picker opened appear too.
  useData((d) => d.customStocks);
  const { stockFocus, stockQuery, stockClose, stockPick, stockCustom } = useApp.getState();
  const open = picker.open && picker.target === target;
  const list = open ? pickerStocks(picker.q) : [];

  return (
    <div data-component="StockPicker" data-key-scope="stockPicker" className="relative">
      <TextField
        value={open ? picker.q : stock ? stockText(stock) : ''}
        onFocus={() => stockFocus(target)}
        onChange={(e) => stockQuery(e.target.value)}
        onBlur={() => setTimeout(stockClose, 120)}
        placeholder="Search film stocks…"
        role="combobox"
        aria-expanded={open}
        aria-autocomplete="list"
        className="w-full"
      />
      {open && (
        <div
          role="listbox"
          className="absolute inset-x-0 top-9 z-30 overflow-auto rounded-control border border-line-popover bg-raised shadow-[0_12px_32px_rgba(0,0,0,.6)]"
          style={{ maxHeight }}
        >
          {list.map((st, i) => {
            const e6 = st.process === 'e6';
            return (
              <div
                key={st.id}
                role="option"
                tabIndex={-1}
                aria-selected={i === picker.hi}
                onMouseDown={(e) => {
                  e.preventDefault();
                  stockPick(st);
                }}
                className={cn(
                  'flex cursor-pointer items-center gap-2.5 px-3 py-2 hover:bg-hover',
                  i === picker.hi ? 'bg-hover' : 'bg-transparent',
                )}
              >
                <span className={cn('text-body', e6 ? 'text-fg-tertiary' : 'text-fg')}>{st.name}</span>
                <span className="font-mono text-[11.5px] text-fg-muted">
                  {PROCESS_LABELS[st.process]}
                  {st.iso !== undefined && <> · ISO {st.iso}</>}
                </span>
                <div className="flex-1" />
                {e6 && (
                  <Badge tone="info" size="inline" className="text-[9px]">
                    NOT SUPPORTED YET
                  </Badge>
                )}
              </div>
            );
          })}
          <div
            onMouseDown={(e) => {
              e.preventDefault();
              void stockCustom();
            }}
            className="cursor-pointer border-t border-line-page px-3 py-[9px] text-[12.5px] text-fg hover:bg-hover"
          >
            + Add custom stock{picker.q.trim() ? ` “${picker.q.trim()}”` : '…'}
          </div>
        </div>
      )}
    </div>
  );
}
