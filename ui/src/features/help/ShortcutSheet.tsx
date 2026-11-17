import { keyLabel } from '../../keys/describe';
import { sheetFor, type SheetGroup } from '../../keys/sheet';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { KeyCap, KeyCaps, SectionLabel } from '../../ui';
import { closeDialog, DialogShell } from '../app/Dialog';

/** The keyboard sheet (`?`): the keys of where it was opened first, then the rest (FR-KEY-03). */
export function ShortcutSheet() {
  const sheet = useApp((s) => s.sheet);
  const setQuery = useApp((s) => s.setSheetQuery);
  const { here, others } = sheetFor(sheet?.context ?? [], sheet?.q ?? '');
  return (
    <DialogShell
      overlay="keys"
      title="Keyboard"
      component="ShortcutSheet"
      screenLabel="Shortcut sheet"
      className="max-h-[calc(100vh-64px)] w-[1040px] max-w-[calc(100vw-64px)]"
    >
      <div
        id={IDS.dialogPrimary.keys}
        tabIndex={-1}
        // As tall while searched as it opened, so the field stays put under the typing.
        className="max-h-[calc(100vh-64px)] min-h-[min(560px,calc(100vh-64px))] overflow-auto rounded-dialog border border-line bg-panel px-[30px] pt-[26px] pb-[30px] outline-none"
      >
        <div className="flex items-baseline gap-3.5 pb-5">
          <span className="text-[17px] font-semibold">Keyboard</span>
          <span className="text-[12.5px] text-fg-tertiary">
            Keys match by position — the same keys work on AZERTY, QWERTZ and other layouts.
          </span>
          <div className="flex-1" />
          <label className="flex h-[26px] w-[220px] items-center gap-2 self-center rounded-control border border-line-card px-2 focus-within:border-accent">
            <KeyCap size="sm">{keyLabel('shortcuts.search')}</KeyCap>
            <input
              id={IDS.sheetSearch}
              value={sheet?.q ?? ''}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search actions or keys"
              aria-label="Search the shortcuts"
              className="h-full min-w-0 flex-1 border-0 bg-transparent text-[12.5px] text-fg outline-none placeholder:text-fg-faint"
            />
          </label>
          <button type="button" onClick={closeDialog} className="px-1.5 py-px text-small text-fg-tertiary">
            Close {keyLabel('dialog.close')}
          </button>
        </div>
        {here.length > 0 && <Groups part="here" groups={here} />}
        {others.length > 0 && (
          <>
            {here.length > 0 && (
              <div className="pt-7 pb-4 font-mono text-badge font-semibold tracking-[.16em] text-fg-faint">
                ALL OTHER KEYS
              </div>
            )}
            <Groups part="others" groups={others} />
          </>
        )}
        {!here.length && !others.length && (
          <div className="py-6 text-[12.5px] text-fg-tertiary">No action or key matches “{sheet?.q}”.</div>
        )}
      </div>
    </DialogShell>
  );
}

function Groups({ part, groups }: { part: 'here' | 'others'; groups: SheetGroup[] }) {
  return (
    <div data-part={part} className="grid grid-cols-[repeat(auto-fit,minmax(300px,1fr))] gap-x-9 gap-y-6">
      {groups.map((g) => (
        // The keys' column is the group's, so its actions line up: as wide as its widest key when that's
        // wider than 112px, as a remapped one can be; a row's keys that don't fit wrap, whole.
        <div
          key={g.title}
          data-group={g.title}
          className="grid grid-cols-[minmax(112px,min-content)_minmax(0,1fr)] content-start gap-x-3 gap-y-2"
        >
          <SectionLabel className="col-span-2 border-b border-line-sheet pb-1">{g.title}</SectionLabel>
          {g.rows.map(({ caps, label }) => (
            <div key={label} className="col-span-2 grid grid-cols-subgrid items-center text-[12.5px] text-fg-soft">
              <KeyCaps keys={caps} />
              <span className="whitespace-pre-wrap">{label}</span>
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}
