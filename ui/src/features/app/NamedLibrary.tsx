// A library of things the user names and keeps: recipes (FR-ADJ-06) and export presets (FR-EXP-08).
import type { ReactNode } from 'react';
import { runCommand } from '../../commands';
import { show, type HintSpec } from '../../keys/hints';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import type { NamedKind } from '../../store/named';
import { TextField } from '../../ui';
import { LibraryRow } from './LibraryRow';
import { LibraryDetail, LibraryDialog } from './LibraryDialog';

const app = () => useApp.getState();

const hints = (use: HintSpec[]): HintSpec[] => [
  { keys: ['named.up', 'named.down'], label: 'choose' },
  ...use,
  show('named.enter', 'edit name'),
  show('named.delete', 'delete'),
  show('dialog.close', 'close'),
];

export interface NamedRow {
  name: string;
  lines: string[];
}

interface NamedLibraryProps {
  kind: NamedKind;
  title: string;
  sub: string;
  component: 'RecipeLibrary' | 'PresetLibrary';
  rows: readonly NamedRow[];
  action?: ReactNode;
  detail: ReactNode;
  /** What its items are to everything else. */
  about: string;
  /** "Delete recipe…". */
  deleteLabel: string;
  empty: ReactNode;
  /** What the dialog does with the selected one, besides naming and deleting it. */
  use?: HintSpec[];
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
  use = [],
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
          <span className="truncate text-body font-medium">{r.name}</span>
          {r.lines.map((line, j) => (
            <span
              key={line}
              className={cn('truncate', j ? 'text-small text-fg-tertiary' : 'font-mono text-meta text-fg-secondary')}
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
                <label htmlFor={IDS.namedName} className="text-control text-fg-tertiary">
                  Name
                </label>
                <TextField
                  // Its name as the library has it, again after a rename or another choice.
                  key={selected.name}
                  id={IDS.namedName}
                  data-key-scope="nameField"
                  defaultValue={selected.name}
                  onBlur={(e) => void app().renameNamed(e.currentTarget.value)}
                  className="h-7.5 text-body"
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
            <p className="text-control leading-[1.55] text-fg-secondary">{about}</p>
          </LibraryDetail>
        )
      }
      hints={hints(use)}
      size="md"
    />
  );
}
