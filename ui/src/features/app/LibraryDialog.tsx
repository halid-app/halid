import type { ReactNode } from 'react';
import { keyLabel } from '../../keys/describe';
import { resolveHints, type HintSpec } from '../../keys/hints';
import { overlayScopes } from '../../keys/scopes';
import { cn } from '../../lib/cn';
import { Button, ButtonKey, HintText } from '../../ui';
import { closeDialog, DialogShell } from './Dialog';

/** The scan-setup library's is the larger; the named libraries' (recipes, presets) the smaller. */
const SIZES = {
  lg: { panel: 'h-155 w-250', columns: 'grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)]' },
  md: { panel: 'h-130 w-215', columns: 'grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)]' },
} as const;

interface LibraryDialogProps {
  overlay: 'setups' | 'recipes' | 'presets';
  /** Open only while its state is there. */
  when: boolean;
  title: string;
  sub: string;
  action?: ReactNode;
  component: string;
  screenLabel: string;
  /** The list's id: it has the focus as the library opens. */
  listId: string;
  listLabel: string;
  activeId: string | undefined;
  rows: readonly ReactNode[];
  empty?: ReactNode;
  detail?: ReactNode;
  hints: readonly HintSpec[];
  actions?: ReactNode;
  size: keyof typeof SIZES;
}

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
      <div className="flex h-13 flex-none items-center gap-3.5 border-b border-line-subtle px-5.5">
        <span className="text-dialog-title font-semibold">{title}</span>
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
            <div className="flex flex-col gap-2 px-5.5 py-3 text-control leading-[1.55] text-fg-secondary">{empty}</div>
          )}
        </div>
        {detail ?? <div />}
      </div>
      <div className="flex h-13 flex-none items-center gap-2 border-t border-line-subtle px-5.5">
        <HintText hints={resolveHints(hints, overlayScopes(overlay))} className="truncate text-fg-faint" />
        <div className="flex-1" />
        <Button variant="ghost" size="30" onClick={closeDialog}>
          Close <ButtonKey>{keyLabel('dialog.close')}</ButtonKey>
        </Button>
        {actions}
      </div>
    </DialogShell>
  );
}

interface LibraryDetailProps {
  fields: ReactNode;
  children: ReactNode;
  /** Delete is pressed twice: armed, it says what goes. */
  deletion: { label: string; armed: boolean; run: () => void };
}

export function LibraryDetail({ fields, children, deletion }: LibraryDetailProps) {
  return (
    <div className="flex flex-col gap-3.5 overflow-auto px-5.5 py-4.5">
      <div className="grid grid-cols-[110px_minmax(0,1fr)] items-center gap-x-3.5 gap-y-2.5">{fields}</div>
      {children}
      <div className="mt-auto flex gap-2">
        <Button variant={deletion.armed ? 'confirm' : 'quiet'} size="28" onClick={deletion.run}>
          {deletion.label}
        </Button>
      </div>
    </div>
  );
}
