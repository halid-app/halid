import { useMemo } from 'react';
import { runCommand } from '../../commands';
import { filterPalette, paletteContext, paletteItems } from '../../commands/palette';
import { keyLabel } from '../../keys/describe';
import { show, type HintSpec } from '../../keys/hints';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { useData } from '../../store/data';
import { useShallow } from 'zustand/react/shallow';
import { SelectionMarker, HintText } from '../../ui';
import { DialogShell } from './Dialog';

const WINDOW = 10;

const HINTS: HintSpec[] = [
  { keys: ['palette.next', 'palette.previous'], each: true, separator: ' / ', label: 'move' },
  show('palette.run', 'run'),
  show('palette.close', 'close'),
];

/** Command palette (`:` or Ctrl K): fuzzy search across every command. */
export function CommandPalette() {
  const palette = useApp((s) => s.palette);
  const screen = useApp((s) => s.screen);
  const rollId = useApp((s) => s.rollId);
  const mode = useApp((s) => s.mode);
  const sleeveOpen = useApp((s) => s.sleeveOpen);
  const selection = useApp((s) => s.selection);
  const query = useApp((s) => s.query);
  // The palette lists rolls and filter values: it follows the library.
  const data = useData(
    useShallow((d) => ({
      rolls: d.rolls,
      order: d.order,
      offline: d.offline,
      view: d.view,
      preferences: d.preferences,
    })),
  );
  const { closePalette, setPaletteQuery, setPaletteHi } = useApp.getState();
  const all = useMemo(
    () =>
      palette.open ? paletteItems(paletteContext({ rollId, screen, mode, sleeveOpen, selection, query }, data)) : [],
    [palette.open, rollId, screen, mode, sleeveOpen, selection, query, data],
  );
  const list = filterPalette(all, palette.q, screen);
  const hi = Math.min(palette.hi, Math.max(0, list.length - 1));
  const start = Math.max(0, hi - (WINDOW - 1));

  return (
    <DialogShell
      open={palette.open}
      onClose={closePalette}
      title="Command palette"
      focusId={IDS.paletteInput}
      component="CommandPalette"
      keyScope="palette"
      screenLabel="Command palette"
      backdrop="bg-black/60"
      placement="top"
      className="flex w-[620px] max-w-[92vw] flex-col rounded-dialog border border-line-popover bg-panel shadow-[0_20px_50px_rgba(0,0,0,.7)]"
    >
      <div className="flex h-[46px] items-center gap-2.5 border-b border-line-card px-3.5">
        <span className="font-mono text-[14px] font-semibold text-accent">{keyLabel('palette.open')}</span>
        <input
          id={IDS.paletteInput}
          value={palette.q}
          onChange={(e) => setPaletteQuery(e.target.value)}
          placeholder="Go to a roll, filter, sort, view…"
          className="h-11 flex-1 border-0 bg-transparent text-[14px] text-fg outline-none"
          aria-label="Command"
        />
        <span className="font-mono text-[11px] text-fg-faint tabular-nums">
          {list.length ? hi + 1 : 0} / {list.length}
        </span>
      </div>
      <div className="flex flex-col py-1.5" role="listbox">
        {list.slice(start, start + WINDOW).map((c, j) => {
          const on = start + j === hi;
          return (
            <div
              key={c.group + c.label}
              role="option"
              tabIndex={-1}
              aria-selected={on}
              onClick={() => {
                setPaletteHi(start + j);
                runCommand('palette.run');
              }}
              className={cn(
                'grid h-8 cursor-pointer grid-cols-[14px_84px_minmax(0,1fr)_auto] items-center gap-2.5 px-3.5 hover:bg-press',
                on ? 'bg-hover' : 'bg-transparent',
              )}
            >
              <SelectionMarker on={on} />
              <span className="font-mono text-badge font-semibold tracking-[.1em] text-fg-faint">
                {c.group.toUpperCase()}
              </span>
              <span className="truncate text-body text-fg">{c.label}</span>
              <span className="font-mono text-[10.5px] text-fg-muted">{keyLabel(c.hintFrom ?? c)}</span>
            </div>
          );
        })}
      </div>
      <HintText
        spaced
        hints={HINTS}
        scopes={['palette']}
        className="border-t border-line-card px-3.5 py-2 text-fg-faint"
      />
    </DialogShell>
  );
}
