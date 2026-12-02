import { useShallow } from 'zustand/react/shallow';
import { runCommand } from '../../commands';
import { framesText, PASTE_GROUPS } from '../../domain/paste';
import { clipboardLabel } from '../../keys/clipboardKeys';
import { keyLabel, keysText } from '../../keys/describe';
import { overlayScopes } from '../../keys/scopes';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { selectedRange } from '../../store/selection';
import { KeyCap } from '../../ui';
import { cancel, ConfirmDialog, ConfirmNote } from '../app/ConfirmDialog';

const PASTE_SCOPES = overlayScopes('paste');

/** Paste, choosing what (FR-ROLL-02): the groups, with what was copied in each. */
export function PasteDialog() {
  const choice = useApp((s) => s.pasteChoice) ?? [];
  // A paste goes to every frame selected (FR-ROLL-03).
  const [first, last] = useApp(useShallow(selectedRange));
  const copied = useData((d) => d.clipboard);
  const film = useData((d) => d.open?.variant.meta.filmType ?? 'c41');
  const from = useData((d) => d.open?.variant.levels.mode ?? 'roll');
  return (
    <ConfirmDialog
      overlay="paste"
      title="Paste settings"
      heading={<>Paste settings to {framesText(first + 1, last + 1)}</>}
      sub={<span className="font-mono text-small text-fg-tertiary">Copied from frame {copied?.index ?? '—'}</span>}
      width="w-150"
      component="PasteDialog"
      actions={[cancel(), { label: 'Paste', command: 'paste.confirm', primary: true }]}
      footnote={
        <span className="font-mono text-hint text-fg-tertiary">
          {keysText(['paste.toggle'], { range: true, scopes: PASTE_SCOPES })} toggle · {clipboardLabel('paste')} reuses
          this selection
        </span>
      }
    >
      {!copied && <ConfirmNote>Nothing copied yet — press {clipboardLabel('copy')} on a frame first.</ConfirmNote>}
      <div className="flex flex-col gap-0.5">
        {PASTE_GROUPS.map(({ group, label, value }) => {
          const on = choice.includes(group);
          // Its own key, as the key map has it: its number unless rebound (FR-KEY-06).
          const key = keyLabel({ command: 'paste.toggle', args: { group } }, PASTE_SCOPES);
          return (
            <button
              key={group}
              type="button"
              onClick={() => runCommand('paste.toggle', { group })}
              className="grid h-8.5 grid-cols-[--spacing(6)_--spacing(4.5)_--spacing(42)_minmax(0,1fr)] items-center gap-2.5 rounded-control px-2 text-left hover:bg-press"
            >
              {key ? <KeyCap>{key}</KeyCap> : <span />}
              <span
                className={cn(
                  'flex size-4 items-center justify-center rounded-badge border font-mono text-caption leading-none font-semibold',
                  on ? 'border-highlight' : 'border-line-emphasis',
                )}
              >
                {on ? '✓' : ''}
              </span>
              <span className="text-body">{label}</span>
              <span className="truncate font-mono text-meta text-fg-tertiary">
                {copied ? value(copied, film, from) : ''}
              </span>
            </button>
          );
        })}
      </div>
      <div className="flex gap-2.5 rounded-control border border-dashed border-line-strong px-3 py-2.5 text-small leading-normal text-fg-secondary">
        <span className="flex-none font-mono text-badge leading-4.5 font-semibold tracking-[.08em] text-fg">
          NEVER PASTED
        </span>
        <span>Crop and frame corners — each frame sits in its own place on the film.</span>
      </div>
    </ConfirmDialog>
  );
}
