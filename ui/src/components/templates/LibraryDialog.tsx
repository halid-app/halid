import type { ReactNode } from 'react';
import { keyLabel } from '../../keys/describe';
import type { HintSpec } from '../../keys/hints';
import { overlayScopes } from '../../keys/scopes';
import { cn } from '../../lib/cn';
import { Button, ButtonKey } from '../atoms';
import { HintText } from '../molecules';
import { closeDialog, DialogShell } from '../organisms/Dialog';

/** The scan-setup library's is the larger; the named libraries' (recipes, presets) the smaller. */
const SIZES = {
  lg: { panel: 'h-[620px] w-[1000px]', columns: 'grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)]' },
  md: { panel: 'h-[520px] w-[860px]', columns: 'grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)]' },
} as const;

interface LibraryDialogProps {
  overlay: 'setups' | 'recipes' | 'presets';
  /** Open only while its state is there. */
  when: boolean;
  title: string;
  /** What the library is, beside its title. */
  sub: string;
  /** The header's button: making a new one. */
  action?: ReactNode;
  component: string;
  screenLabel: string;
  /** The list's id: it has the focus as the library opens. */
  listId: string;
  listLabel: string;
  /** The chosen row's element id. */
  activeId: string | undefined;
  /** The list's rows (LibraryRow). */
  rows: readonly ReactNode[];
  /** What the list shows while it has none. */
  empty?: ReactNode;
  /** The chosen item's pane (LibraryDetail), beside the list. */
  detail?: ReactNode;
  hints: readonly HintSpec[];
  /** Right of Close: the button that uses the chosen one. */
  actions?: ReactNode;
  size: keyof typeof SIZES;
}

/**
 * A library (the scan setups, the recipes, the export presets): its items
 * in a list, the chosen one's pane beside it, and a footer naming the keys.
 */
export function LibraryDialog({
  overlay,
  when,
  title,
  sub,
  action,
  component,
  screenLabel,
  listId,
  listLabel,
  activeId,
  rows,
  empty,
  detail,
  hints,
  actions,
  size,
}: LibraryDialogProps) {
  return (
    <DialogShell
      overlay={overlay}
      when={when}
      title={title}
      focusId={listId}
      component={component}
      screenLabel={screenLabel}
      className={cn(
        'flex max-w-full flex-col overflow-hidden rounded-dialog border border-line bg-panel',
        SIZES[size].panel,
      )}
    >
      <div className="flex h-[52px] flex-none items-center gap-3.5 border-b border-line-subtle px-[22px]">
        <span className="text-[16px] font-semibold">{title}</span>
        <span className="truncate text-small text-fg-muted">{sub}</span>
        <div className="flex-1" />
        {action}
      </div>
      <div className={cn('grid min-h-0 flex-1', SIZES[size].columns)}>
        <div
          id={listId}
          role="listbox"
          aria-label={listLabel}
          aria-activedescendant={activeId}
          tabIndex={0}
          className="overflow-auto border-r border-line-subtle py-2 outline-none"
        >
          {rows}
          {!rows.length && empty && (
            <div className="flex flex-col gap-2 px-[22px] py-3 text-[12.5px] leading-[1.55] text-fg-secondary">
              {empty}
            </div>
          )}
        </div>
        {detail ?? <div />}
      </div>
      <div className="flex h-[52px] flex-none items-center gap-2 border-t border-line-subtle px-[22px]">
        <HintText hints={hints} scopes={overlayScopes(overlay)} className="truncate text-fg-faint" />
        <div className="flex-1" />
        <Button variant="ghost" size="lg" onClick={closeDialog}>
          Close <ButtonKey>{keyLabel('dialog.close')}</ButtonKey>
        </Button>
        {actions}
      </div>
    </DialogShell>
  );
}

interface LibraryDetailProps {
  /** Its fields, each a label and its input, in a grid. */
  fields: ReactNode;
  /** Under them: what it holds, what it is to everything else. */
  children: ReactNode;
  /** Delete, pressed twice: armed, it says what goes. */
  deletion: { label: string; armed: boolean; run: () => void };
}

/** The chosen item's pane: its fields, what else it shows, and Delete at the bottom. */
export function LibraryDetail({ fields, children, deletion }: LibraryDetailProps) {
  return (
    <div className="flex flex-col gap-3.5 overflow-auto px-[22px] py-[18px]">
      <div className="grid grid-cols-[110px_minmax(0,1fr)] items-center gap-x-3.5 gap-y-2.5">{fields}</div>
      {children}
      <div className="mt-auto flex gap-2">
        <Button variant={deletion.armed ? 'confirm' : 'quiet'} size="md" onClick={deletion.run}>
          {deletion.label}
        </Button>
      </div>
    </div>
  );
}
