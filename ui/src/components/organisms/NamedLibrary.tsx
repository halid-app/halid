// A library of things the user names and keeps (recipes, FR-ADJ-06; export
// presets, FR-EXP-08): its items in order, and the selected one's name and
// what it holds. ↑ ↓ (or j k) choose, ↵ edits the name, ⌫ deletes (pressed
// twice); each library adds its own keys.
import type { ReactNode } from 'react';
import { runCommand } from '../../commands';
import { keyLabel, keysText } from '../../keys/describe';
import type { Scope } from '../../keys/scopes';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import type { NamedKind } from '../../store/named';
import { Button, ButtonKey, SelectionMarker, TextField } from '../atoms';
import { DialogShell } from './Dialog';

const app = () => useApp.getState();

/** An item as its row shows it: its name, then a line or two about it. */
export interface NamedRow {
  name: string;
  lines: string[];
}

interface NamedLibraryProps {
  kind: NamedKind;
  title: string;
  /** What the library is, beside its title. */
  sub: string;
  component: 'RecipeLibrary' | 'PresetLibrary';
  rows: readonly NamedRow[];
  /** The header's button, if any: making a new one. */
  action?: ReactNode;
  /** What the selected item holds, under its name. */
  detail: ReactNode;
  /** What its items are to everything else. */
  about: string;
  /** "Delete recipe…". */
  deleteLabel: string;
  /** What the list shows while it's empty. */
  empty: ReactNode;
}

function Row({ row, at, selected }: { row: NamedRow; at: number; selected: boolean }) {
  return (
    <div
      id={`named-${at}`}
      role="option"
      aria-selected={selected}
      tabIndex={-1}
      data-component="NamedRow"
      onClick={() => app().selectNamed(at)}
      onDoubleClick={() => app().enterNamed()}
      className={cn(
        'grid cursor-pointer grid-cols-[12px_minmax(0,1fr)] gap-x-2.5 gap-y-1 py-2.5 pr-[18px] pl-2.5 hover:bg-row-hover',
        selected && 'bg-press hover:bg-press',
      )}
    >
      <SelectionMarker on={selected} className="row-span-3 text-[11px]" />
      <span className="truncate text-[13px] font-medium">{row.name}</span>
      {row.lines.map((line, i) => (
        <span
          key={line}
          className={cn('truncate', i ? 'text-small text-fg-tertiary' : 'font-mono text-[11.5px] text-fg-secondary')}
        >
          {line}
        </span>
      ))}
    </div>
  );
}

export function NamedLibrary({
  kind,
  title,
  sub,
  component,
  rows,
  action,
  detail,
  about,
  deleteLabel,
  empty,
}: NamedLibraryProps) {
  const open = useApp((s) => s.overlay === kind);
  const lib = useApp((s) => (s.named?.kind === kind ? s.named : null));
  const at = lib ? Math.min(lib.selected, rows.length - 1) : 0;
  const selected = rows[at];
  const scope: Scope[] = [`dialog.${kind}`];
  const close = () => runCommand('dialog.close');
  const hint = [
    `${keysText(['named.up', 'named.down'], { scopes: scope })} choose`,
    `${keyLabel('named.enter', scope)} edit name`,
    `${keyLabel('named.delete', scope)} delete`,
    `${keyLabel('dialog.close')} close`,
  ].join(' · ');
  return (
    <DialogShell
      open={open && !!lib}
      onClose={close}
      title={title}
      focusId={IDS.namedList}
      component={component}
      screenLabel={title}
      className="flex h-[520px] w-[860px] max-w-full flex-col overflow-hidden rounded-dialog border border-line bg-panel"
    >
      <div className="flex h-[52px] flex-none items-center gap-3.5 border-b border-line-subtle px-[22px]">
        <span className="text-[16px] font-semibold">{title}</span>
        <span className="truncate text-small text-fg-muted">{sub}</span>
        <div className="flex-1" />
        {action}
      </div>
      <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)]">
        <div
          id={IDS.namedList}
          role="listbox"
          aria-label={title}
          aria-activedescendant={selected ? `named-${at}` : undefined}
          tabIndex={0}
          className="overflow-auto border-r border-line-subtle py-2 outline-none"
        >
          {rows.map((r, i) => (
            <Row key={r.name} row={r} at={i} selected={i === at} />
          ))}
          {!rows.length && (
            <div className="flex flex-col gap-2 px-[22px] py-3 text-[12.5px] leading-[1.55] text-fg-secondary">
              {empty}
            </div>
          )}
        </div>
        {selected ? (
          <div className="flex flex-col gap-3.5 overflow-auto px-[22px] py-[18px]">
            <div className="grid grid-cols-[110px_minmax(0,1fr)] items-center gap-x-3.5 gap-y-2.5">
              <label htmlFor={IDS.namedName} className="text-[12.5px] text-fg-tertiary">
                Name
              </label>
              <TextField
                // Its name as the library has it, again after a rename or another choice.
                key={selected.name}
                id={IDS.namedName}
                data-key-scope="nameField"
                defaultValue={selected.name}
                onBlur={(e) => void app().renameNamed(e.currentTarget.value)}
                className="h-[30px] text-[13px]"
              />
              {detail}
            </div>
            <p className="text-[12.5px] leading-[1.55] text-fg-secondary">{about}</p>
            <div className="mt-auto flex gap-2">
              <Button
                variant={lib?.armed === selected.name ? 'confirm' : 'quiet'}
                size="md"
                onClick={() => runCommand('named.delete')}
              >
                {lib?.armed === selected.name ? `Delete “${selected.name}”` : deleteLabel}
              </Button>
            </div>
          </div>
        ) : (
          <div />
        )}
      </div>
      <div className="flex h-[52px] flex-none items-center gap-2 border-t border-line-subtle px-[22px]">
        <span className="truncate font-mono text-[10.5px] text-fg-faint">{hint}</span>
        <div className="flex-1" />
        <Button variant="ghost" size="lg" onClick={close}>
          Close <ButtonKey>{keyLabel('dialog.close')}</ButtonKey>
        </Button>
      </div>
    </DialogShell>
  );
}
