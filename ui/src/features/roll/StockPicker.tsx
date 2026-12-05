import { useEffect, useRef } from 'react';
import type { Process, Stock } from '../../backend/contract.gen';
import { PROCESS_LABELS, PROCESS_NOTICES, pickerStocks, stockText } from '../../domain/stocks';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import type { CustomStockDraft } from '../../store/pickers';
import { useData } from '../../store/data';
import { Badge, Button, ButtonKey, Segmented, SectionLabel, TextField } from '../../ui';

const PROCESSES = (Object.keys(PROCESS_LABELS) as Process[]).map((value) => ({ value, label: PROCESS_LABELS[value] }));

/** "+ Add custom stock": its name, process and ISO (FR-LIB-03). */
function CustomStockForm({ draft }: { draft: CustomStockDraft }) {
  const { stockCustomSet, stockCustomAdd, stockCustomCancel } = useApp.getState();
  const notice = PROCESS_NOTICES[draft.process];
  // Typing goes on in the form: its name first.
  const name = useRef<HTMLInputElement>(null);
  useEffect(() => name.current?.focus(), []);
  return (
    <form
      data-key-scope="customStock"
      aria-label="New custom stock"
      onSubmit={(e) => {
        e.preventDefault();
        void stockCustomAdd();
      }}
      className="flex flex-col gap-3 p-3"
    >
      <SectionLabel>NEW CUSTOM STOCK</SectionLabel>
      <div className="grid grid-cols-[--spacing(16)_minmax(0,1fr)] items-center gap-x-3 gap-y-2.5 text-control">
        <span className="text-fg-tertiary">Name</span>
        <TextField
          ref={name}
          value={draft.name}
          onChange={(e) => stockCustomSet({ name: e.target.value })}
          placeholder="Lomography 400"
          aria-label="Name"
        />
        <span className="text-fg-tertiary">Process</span>
        <Segmented
          options={PROCESSES}
          value={draft.process}
          onChange={(process) => stockCustomSet({ process })}
          className="justify-self-start"
          aria-label="Process"
        />
        <span className="text-fg-tertiary">ISO</span>
        <TextField
          mono
          inputMode="numeric"
          value={draft.iso}
          onChange={(e) => stockCustomSet({ iso: e.target.value.replace(/\D/g, '').slice(0, 5) })}
          placeholder="Optional"
          aria-label="ISO"
          className="w-25"
        />
      </div>
      {notice && <div className="text-small text-fg-tertiary">{notice}</div>}
      <div className="flex justify-end gap-2">
        <Button size="26" onClick={stockCustomCancel}>
          Back <ButtonKey>{keyLabel('stock.cancelCustom', ['customStock'])}</ButtonKey>
        </Button>
        <Button type="submit" variant="primary" size="26">
          Add stock <ButtonKey>{keyLabel('stock.addCustom', ['customStock'])}</ButtonKey>
        </Button>
      </div>
    </form>
  );
}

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
  // Back from the custom-stock form (Esc, or its button): typing goes on in the search.
  const search = useRef<HTMLInputElement>(null);
  const custom = open && !!picker.custom;
  const wasCustom = useRef(false);
  useEffect(() => {
    if (wasCustom.current && !custom && open) search.current?.focus();
    wasCustom.current = custom;
  }, [custom, open]);

  return (
    <div
      data-component="StockPicker"
      // The list's keys, but while a custom stock is entered: then they're the form's.
      data-key-scope={custom ? undefined : 'stockPicker'}
      className="relative"
      // It closes when focus has left it, not when focus moves into its custom-stock form.
      onBlur={(e) => {
        const el = e.currentTarget;
        setTimeout(() => el.isConnected && !el.contains(document.activeElement) && stockClose(), 120);
      }}
    >
      <TextField
        ref={search}
        value={open ? picker.q : stock ? stockText(stock) : ''}
        onFocus={() => stockFocus(target)}
        onChange={(e) => stockQuery(e.target.value)}
        placeholder="Search film stocks…"
        role="combobox"
        aria-expanded={open}
        aria-autocomplete="list"
        className="w-full"
      />
      {open && (
        <div
          role={picker.custom ? 'group' : 'listbox'}
          // Not a Tab stop (Chromium makes a scroller one): the search field keeps focus, and ↑ ↓ move through it.
          tabIndex={-1}
          className="absolute inset-x-0 top-full z-30 mt-1 overflow-auto rounded-control border border-line-popover bg-raised shadow-popover"
          style={{ maxHeight }}
          // Except in a text field, a click keeps focus: WebKit focuses nothing for a button, so it would leave the picker.
          onMouseDown={(e) => {
            if (!(e.target as HTMLElement).closest('input')) e.preventDefault();
          }}
        >
          {picker.custom && <CustomStockForm draft={picker.custom} />}
          {!picker.custom &&
            list.map((st, i) => {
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
                  <span className="font-mono text-meta text-fg-tertiary">
                    {PROCESS_LABELS[st.process]}
                    {st.iso !== undefined && <> · ISO {st.iso}</>}
                  </span>
                  <div className="flex-1" />
                  {e6 && (
                    <Badge tone="info" size="inline" className="text-mini">
                      NOT SUPPORTED YET
                    </Badge>
                  )}
                </div>
              );
            })}
          {!picker.custom && (
            <div
              onMouseDown={(e) => {
                e.preventDefault();
                stockCustom();
              }}
              className="cursor-pointer border-t border-line-page px-3 py-2.25 text-control text-fg hover:bg-hover"
            >
              + Add custom stock{picker.q.trim() ? ` “${picker.q.trim()}”` : '…'}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
