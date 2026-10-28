import { useEffect, useRef } from 'react';
import { runCommand } from '../../commands';
import { keyLabel } from '../../keys/describe';
import { show, type HintSpec } from '../../keys/hints';
import { keyGroups, type KeyRow } from '../../keys/remap';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { preferences, useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { Button, ButtonKey, KeyCap } from '../atoms';
import { SheetDialog } from '../templates/SheetDialog';

const PRESET_NAMES = { letters: 'Letters', numpad: 'Numpad' } as const;

const HINTS: HintSpec[] = [
  // ↑ ↓, not the J K the list takes too.
  { keys: ['keymap.previous', 'keymap.next'], family: 'named', label: 'move' },
  show('keymap.change', 'change'),
  show('keymap.reset', 'preset’s key'),
  show('dialog.close', 'close'),
];

/**
 * Keys (FR-KEY-06), opened from Preferences: every action that can be
 * rebound, as the shortcut sheet groups them. ↵ waits for the chosen
 * action's new key, ⌫ takes it back to the preset's; a key that's taken,
 * the menu's or the clipboard's is refused and says why.
 */
export function KeymapDialog() {
  const remap = useApp((s) => (s.overlay === 'keymap' ? s.remap : null));
  const overrides = useData((s) => s.keymap);
  const preset = useData((s) => preferences(s).keys);
  const setQuery = useApp((s) => s.setRemapQuery);
  const groups = remap ? keyGroups(preset, overrides, remap.q) : [];
  const hi = remap ? Math.min(remap.hi, Math.max(0, groups.flatMap((g) => g.rows).length - 1)) : 0;

  // The chosen row stays in sight as ↑ ↓ move it.
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const sc = list.current;
    const el = sc?.querySelector<HTMLElement>('[aria-current="true"]');
    if (!sc || !el) return;
    if (el.offsetTop < sc.scrollTop) sc.scrollTop = el.offsetTop;
    else if (el.offsetTop + el.offsetHeight > sc.scrollTop + sc.clientHeight)
      sc.scrollTop = el.offsetTop + el.offsetHeight - sc.clientHeight;
  }, [hi, remap?.q]);

  let at = 0;
  return (
    <SheetDialog
      overlay="keymap"
      when={!!remap}
      title="Keys"
      aside={<span className="text-small text-fg-tertiary">{PRESET_NAMES[preset]} preset</span>}
      tools={
        <label className="flex h-[26px] w-[220px] items-center gap-2 self-center rounded-control border border-line-card px-2 focus-within:border-accent">
          <KeyCap size="sm">{keyLabel('keymap.search')}</KeyCap>
          <input
            id={IDS.keymapSearch}
            data-key-scope="keymapSearch"
            value={remap?.q ?? ''}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search actions or keys"
            aria-label="Search the actions"
            className="h-full min-w-0 flex-1 border-0 bg-transparent text-[12.5px] text-fg outline-none placeholder:text-fg-faint"
          />
        </label>
      }
      hints={HINTS}
      actions={
        <>
          <Button size="sm" variant="quiet" onClick={() => runCommand('keymap.import')}>
            Import…
          </Button>
          <Button size="sm" variant="quiet" onClick={() => runCommand('keymap.export')}>
            Export…
          </Button>
          <Button
            size="sm"
            variant="quiet"
            disabled={!overrides.some((o) => o.preset === preset)}
            onClick={() => runCommand('keymap.resetAll')}
          >
            All back to the preset
          </Button>
        </>
      }
      component="KeymapDialog"
      screenLabel="Keys"
      className="h-[calc(100vh-64px)] max-h-[720px] w-[760px]"
    >
      <div
        ref={list}
        id={IDS.dialogPrimary.keymap}
        tabIndex={-1}
        role="listbox"
        aria-label="Actions and their keys"
        aria-activedescendant={groups.length ? `keyrow-${hi}` : undefined}
        className="relative min-h-0 flex-1 overflow-auto px-[22px] pt-3 pb-4 outline-none"
      >
        {groups.map((g) => (
          <div key={g.title} data-group={g.title} className="pb-4">
            <div className="border-b border-line-sheet pb-1 font-mono text-label font-semibold tracking-[.16em] text-fg-muted">
              {g.title}
            </div>
            {g.rows.map((row) => {
              const i = at++;
              return (
                <Row
                  key={`${row.action.scope} ${row.action.command} ${JSON.stringify(row.action.args ?? null)}`}
                  row={row}
                  at={i}
                  chosen={i === hi}
                  capturing={i === hi && !!remap?.capturing}
                  note={i === hi ? (remap?.note ?? null) : null}
                />
              );
            })}
          </div>
        ))}
        {!groups.length && (
          <div className="py-6 text-[12.5px] text-fg-tertiary">No action or key matches “{remap?.q}”.</div>
        )}
      </div>
    </SheetDialog>
  );
}

function Caps({ keys, faint }: { keys: string[][]; faint?: boolean }) {
  return (
    <span className={cn('flex flex-wrap items-center gap-1', faint && 'opacity-60')}>
      {keys.map((caps, i) => (
        <span key={i} className="flex items-center gap-1">
          {i > 0 && <span className="text-fg-faint">/</span>}
          {caps.map((k, j) => (
            <KeyCap key={j} size="md">
              {k}
            </KeyCap>
          ))}
        </span>
      ))}
    </span>
  );
}

function Row({
  row,
  at,
  chosen,
  capturing,
  note,
}: {
  row: KeyRow;
  at: number;
  chosen: boolean;
  capturing: boolean;
  note: string | null;
}) {
  return (
    <div
      id={`keyrow-${at}`}
      data-component="KeyRow"
      data-command={row.action.command}
      role="option"
      tabIndex={-1}
      aria-selected={chosen}
      aria-current={chosen || undefined}
      onClick={() => useApp.getState().chooseRemap(at)}
      onDoubleClick={() => runCommand('keymap.change')}
      className={cn(
        'grid cursor-pointer grid-cols-[12px_minmax(0,1fr)_auto] items-center gap-x-2.5 gap-y-1 border-b border-line-subtle py-[7px] pr-1 text-[12.5px]',
        chosen && 'bg-job-selected',
      )}
    >
      <span
        className={cn('font-mono text-[11px] font-semibold', chosen ? 'text-accent' : 'text-transparent')}
        aria-hidden
      >
        ▸
      </span>
      <span className="min-w-0 truncate text-fg-soft">
        {row.label}
        <span className="pl-2 text-fg-faint">{row.where}</span>
      </span>
      <span className="flex min-h-5 items-center gap-3">
        {row.changed && !capturing && (
          <span className="flex items-center gap-1.5 text-small text-fg-faint" title="The preset’s keys">
            was <Caps keys={row.presetCaps} faint />
          </span>
        )}
        {capturing ? (
          <span data-part="capturing" className="text-small text-fg">
            Press the new key · {keyLabel('dialog.close')} cancels
          </span>
        ) : (
          <Caps keys={row.caps} />
        )}
        {chosen && !capturing && <ButtonKey className="text-fg-tertiary">{keyLabel('keymap.change')}</ButtonKey>}
      </span>
      {note && (
        <span data-part="refused" role="alert" className="col-span-2 col-start-2 text-small text-fg">
          {note}
        </span>
      )}
    </div>
  );
}
