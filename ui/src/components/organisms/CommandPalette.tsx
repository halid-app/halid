import { useMemo, type KeyboardEvent } from 'react';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { buildCommands, filterCommands, runCommand } from '../../store/commands';
import { IDS } from '../../store/dom';
import { useCurRoll } from '../../store/hooks';
import { SelectionMarker } from '../atoms';
import { DialogShell } from './Dialog';

const WINDOW = 10;

/** Command palette (`:` or Ctrl K): fuzzy search across every command. */
export function CommandPalette() {
  const palette = useApp((s) => s.palette);
  const screen = useApp((s) => s.screen);
  const rolls = useApp((s) => s.rolls);
  const roll = useCurRoll();
  const { closePalette, setPaletteQuery, setPaletteHi } = useApp.getState();
  const all = useMemo(() => (palette.open ? buildCommands(rolls, roll) : []), [palette.open, rolls, roll]);
  const list = filterCommands(all, palette.q, screen);
  const hi = Math.min(palette.hi, Math.max(0, list.length - 1));
  const start = Math.max(0, hi - (WINDOW - 1));

  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    const ctl = e.ctrlKey || e.metaKey;
    let d = 0;
    if (e.key === 'ArrowDown' || (ctl && (e.code === 'KeyJ' || e.code === 'KeyN'))) d = 1;
    else if (e.key === 'ArrowUp' || (ctl && (e.code === 'KeyK' || e.code === 'KeyP'))) d = -1;
    if (d) {
      e.preventDefault();
      setPaletteHi(Math.max(0, Math.min(list.length - 1, hi + d)));
    } else if (e.key === 'Enter') {
      e.preventDefault();
      runCommand(list[hi]);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      closePalette();
    }
  };

  return (
    <DialogShell
      open={palette.open}
      onClose={closePalette}
      title="Command palette"
      focusId={IDS.paletteInput}
      component="CommandPalette"
      screenLabel="Command palette"
      backdrop="bg-black/60"
      placement="top"
      className="flex w-[620px] max-w-[92vw] flex-col rounded-dialog border border-line-popover bg-panel shadow-[0_20px_50px_rgba(0,0,0,.7)]"
    >
      <div className="flex h-[46px] items-center gap-2.5 border-b border-line-card px-3.5">
        <span className="font-mono text-[14px] font-semibold text-accent">:</span>
        <input
          id={IDS.paletteInput}
          value={palette.q}
          onChange={(e) => setPaletteQuery(e.target.value)}
          onKeyDown={onKeyDown}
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
              onClick={() => runCommand(c)}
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
              <span className="font-mono text-[10.5px] text-fg-muted">{c.hint}</span>
            </div>
          );
        })}
      </div>
      <div className="flex gap-4 border-t border-line-card px-3.5 py-2 font-mono text-[10.5px] text-fg-faint">
        <span>Ctrl J / Ctrl K move</span>
        <span>↵ run</span>
        <span>Esc close</span>
      </div>
    </DialogShell>
  );
}
