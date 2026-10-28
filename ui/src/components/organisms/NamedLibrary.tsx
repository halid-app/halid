// A library of things the user names and keeps (recipes, FR-ADJ-06; export
// presets, FR-EXP-08): its items in order, and the selected one's name and
// what it holds. ↑ ↓ (or j k) choose, ↵ edits the name, ⌫ deletes (pressed
// twice); each library adds its own keys.
import type { ReactNode } from 'react';
import { runCommand } from '../../commands';
import { show, type HintSpec } from '../../keys/hints';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import type { NamedKind } from '../../store/named';
import { TextField } from '../atoms';
import { LibraryRow } from '../molecules';
import { LibraryDetail, LibraryDialog } from '../templates/LibraryDialog';

const app = () => useApp.getState();

const HINTS: HintSpec[] = [
  { keys: ['named.up', 'named.down'], label: 'choose' },
  show('named.enter', 'edit name'),
  show('named.delete', 'delete'),
  show('dialog.close', 'close'),
];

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
  const lib = useApp((s) => (s.named?.kind === kind ? s.named : null));
  const at = lib ? Math.min(lib.selected, rows.length - 1) : 0;
  const selected = rows[at];
  const armed = !!selected && lib?.armed === selected.name;
  return (
    <LibraryDialog
      overlay={kind}
      when={!!lib}
      title={title}
      sub={sub}
      action={action}
      component={component}
      screenLabel={title}
      listId={IDS.namedList}
      listLabel={title}
      activeId={selected && `named-${at}`}
      rows={rows.map((r, i) => (
        <LibraryRow
          key={r.name}
          id={`named-${i}`}
          selected={i === at}
          component="NamedRow"
          onClick={() => app().selectNamed(i)}
          onDoubleClick={() => app().enterNamed()}
        >
          <span className="truncate text-[13px] font-medium">{r.name}</span>
          {r.lines.map((line, j) => (
            <span
              key={line}
              className={cn(
                'truncate',
                j ? 'text-small text-fg-tertiary' : 'font-mono text-[11.5px] text-fg-secondary',
              )}
            >
              {line}
            </span>
          ))}
        </LibraryRow>
      ))}
      empty={empty}
      detail={
        selected && (
          <LibraryDetail
            fields={
              <>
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
              </>
            }
            deletion={{
              label: armed ? `Delete “${selected.name}”` : deleteLabel,
              armed,
              run: () => runCommand('named.delete'),
            }}
          >
            <p className="text-[12.5px] leading-[1.55] text-fg-secondary">{about}</p>
          </LibraryDetail>
        )
      }
      hints={HINTS}
      size="md"
    />
  );
}
