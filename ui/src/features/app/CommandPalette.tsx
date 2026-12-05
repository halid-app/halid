import { useEffect, useMemo, useRef } from 'react';
import { runCommand } from '../../commands';
import { filterPalette, itemKey, paletteContext, paletteItems } from '../../commands/palette';
import { keyLabel } from '../../keys/describe';
import { resolveHints, show, type HintSpec } from '../../keys/hints';
import { cn } from '../../lib/cn';
import { keepInView } from '../../lib/scroll';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { useData } from '../../store/data';
import { useShallow } from 'zustand/react/shallow';
import { SelectionMarker, HintText } from '../../ui';
import { DialogShell } from './Dialog';

const HINTS: HintSpec[] = [
  { keys: ['palette.next', 'palette.previous'], each: true, separator: ' / ', label: 'move' },
  show('palette.run', 'run'),
  show('palette.close', 'close'),
];

export function CommandPalette() {
  const palette = useApp((s) => s.palette);
  const screen = useApp((s) => s.screen);
  const rollId = useApp((s) => s.rollId);
  const libSel = useApp((s) => s.libSel);
  const mode = useApp((s) => s.mode);
  const sleeveOpen = useApp((s) => s.sleeveOpen);
  const selection = useApp((s) => s.selection);
  const query = useApp((s) => s.query);
  const active = useApp((s) => s.active);
  const imp = useApp((s) => s.imp);
  // The palette lists rolls and filter values: it follows the library.
  const data = useData(
    useShallow((d) => ({
      rolls: d.rolls,
      order: d.order,
      offline: d.offline,
      view: d.view,
      preferences: d.preferences,
      open: d.open,
      frames: d.frames,
    })),
  );
  const { closePalette, setPaletteQuery, setPaletteHi } = useApp.getState();
  const all = useMemo(
    () =>
      palette.open
        ? paletteItems(
            paletteContext({ rollId, libSel, screen, mode, sleeveOpen, selection, query, active, imp }, data),
          )
        : [],
    [palette.open, rollId, libSel, screen, mode, sleeveOpen, selection, query, active, imp, data],
  );
  const list = filterPalette(all, palette.q, screen);
  const hi = Math.min(palette.hi, Math.max(0, list.length - 1));

  const rows = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = rows.current?.children[hi];
    if (rows.current && el instanceof HTMLElement) keepInView(rows.current, el);
  }, [hi, palette.q, palette.open]);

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
      className="flex w-155 max-w-[92vw] flex-col rounded-dialog border border-line-popover bg-panel shadow-palette"
    >
      <div className="flex h-11.5 flex-none items-center gap-2.5 border-b border-line-card px-3.5">
        <span className="font-mono text-subheading font-semibold text-accent">{keyLabel('palette.open')}</span>
        <input
          id={IDS.paletteInput}
          value={palette.q}
          onChange={(e) => setPaletteQuery(e.target.value)}
          placeholder="Go to a roll, filter, sort, view…"
          className="h-11 flex-1 border-0 bg-transparent text-subheading text-fg outline-none"
          aria-label="Command"
        />
        {list.length > 0 && (
          <span className="font-mono text-caption text-fg-tertiary tabular-nums">
            {hi + 1} / {list.length}
          </span>
        )}
      </div>
      {/* Ten rows, fewer on a short window: the palette stays clear of the key-hint line. */}
      <div className="flex min-h-0 flex-col py-1.5">
        <div ref={rows} role="listbox" className="relative max-h-80 scrollbar-none overflow-y-auto">
          {list.length === 0 && (
            <p data-part="nothing" className="px-3.5 py-2 text-body text-fg-tertiary">
              No command matches “{palette.q.trim()}”
            </p>
          )}
          {list.map((c, i) => {
            const on = i === hi;
            return (
              <div
                key={itemKey(c)}
                role="option"
                tabIndex={-1}
                aria-selected={on}
                onClick={() => {
                  setPaletteHi(i);
                  runCommand('palette.run');
                }}
                className={cn(
                  'grid h-8 cursor-pointer grid-cols-[--spacing(3.5)_--spacing(21)_minmax(0,1fr)_auto] items-center gap-2.5 px-3.5 hover:bg-press',
                  on ? 'bg-hover' : 'bg-transparent',
                )}
              >
                <SelectionMarker on={on} />
                <span className="font-mono text-badge font-semibold tracking-[.1em] text-fg-muted">
                  {c.group.toUpperCase()}
                </span>
                <span className="truncate text-body text-fg">{c.label}</span>
                <span className="font-mono text-hint text-fg-tertiary">{keyLabel(c.hintFrom ?? c)}</span>
              </div>
            );
          })}
        </div>
      </div>
      <HintText
        spaced
        hints={resolveHints(HINTS, ['palette'])}
        className="flex-none border-t border-line-card px-3.5 py-2 text-fg-tertiary"
      />
    </DialogShell>
  );
}
