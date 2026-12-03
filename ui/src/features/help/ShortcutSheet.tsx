import { keyLabel } from '../../keys/describe';
import { sheetFor, type SheetGroup } from '../../keys/sheet';
import { commandTitle } from '../../commands';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { KeyCap, KeyCaps, SectionLabel } from '../../ui';
import { SheetDialog } from '../app/SheetDialog';

/** The keys of where it was opened first, then the rest (FR-KEY-03). */
export function ShortcutSheet() {
  const sheet = useApp((s) => s.sheet);
  const setQuery = useApp((s) => s.setSheetQuery);
  const { here, others } = sheetFor(sheet?.context ?? [], sheet?.q ?? '');
  return (
    <SheetDialog
      overlay="keys"
      title={commandTitle('shortcuts.toggle')}
      aside={
        <span className="min-w-0 text-control text-fg-tertiary">
          Keys match by position — the same keys work on AZERTY, QWERTZ and other layouts.
        </span>
      }
      tools={
        <label className="flex h-6.5 w-55 flex-none items-center gap-2 self-center rounded-control border border-line-card px-2 focus-within:border-accent">
          <KeyCap size="sm">{keyLabel('shortcuts.search')}</KeyCap>
          <input
            id={IDS.sheetSearch}
            value={sheet?.q ?? ''}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search actions or keys"
            aria-label="Search the shortcuts"
            className="h-full min-w-0 flex-1 border-0 bg-transparent text-control text-fg outline-none placeholder:text-fg-tertiary"
          />
        </label>
      }
      component="ShortcutSheet"
      screenLabel="Shortcut sheet"
      // As tall while searched as it opened, so the field stays put under the typing.
      className="min-h-[min(--spacing(140),100%)] w-260"
    >
      <div
        id={IDS.dialogPrimary.keys}
        tabIndex={0}
        role="region"
        aria-label="Shortcuts"
        className="min-h-0 overflow-auto px-5.5 pt-4 pb-6 outline-none"
      >
        {here.length > 0 && <Groups part="here" groups={here} />}
        {others.length > 0 && (
          <>
            {here.length > 0 && <SectionLabel className="pt-7 pb-4 text-badge">ALL OTHER KEYS</SectionLabel>}
            <Groups part="others" groups={others} />
          </>
        )}
        {!here.length && !others.length && (
          <div className="py-6 text-control text-fg-tertiary">No action or key matches “{sheet?.q}”.</div>
        )}
      </div>
    </SheetDialog>
  );
}

function Groups({ part, groups }: { part: 'here' | 'others'; groups: SheetGroup[] }) {
  return (
    <div data-part={part} className="grid grid-cols-[repeat(auto-fit,minmax(--spacing(75),1fr))] gap-x-9 gap-y-6">
      {groups.map((g) => (
        // The keys' column is the group's, so its actions line up; a remapped key can widen it, and keys wrap whole.
        <div
          key={g.title}
          data-group={g.title}
          className="grid grid-cols-[minmax(--spacing(28),min-content)_minmax(0,1fr)] content-start gap-x-3 gap-y-2"
        >
          <SectionLabel className="col-span-2 border-b border-line-sheet pb-1">{g.title}</SectionLabel>
          {g.rows.map(({ caps, label }) => (
            <div key={label} className="col-span-2 grid grid-cols-subgrid items-center text-control text-fg-soft">
              <KeyCaps keys={caps} />
              <span className="whitespace-pre-wrap">{label}</span>
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}
