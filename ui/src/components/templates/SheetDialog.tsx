import type { ReactNode } from 'react';
import { keyLabel } from '../../keys/describe';
import type { HintSpec } from '../../keys/hints';
import { overlayScopes, type Scope } from '../../keys/scopes';
import { cn } from '../../lib/cn';
import type { IDS } from '../../store/dom';
import { HintText } from '../molecules';
import { closeDialog, DialogShell } from '../organisms/Dialog';

interface SheetDialogProps {
  overlay: keyof typeof IDS.dialogPrimary;
  /** Open only while its data is there. */
  when?: boolean;
  /** Accessible title; also the heading, unless `heading` says otherwise. */
  title: string;
  heading?: ReactNode;
  /** Beside the heading: the version, the preset, a date. */
  aside?: ReactNode;
  /** At the header's end, before Close: Keys' search. */
  tools?: ReactNode;
  /** Close's id, when Close is the overlay's primary element (Preferences). */
  closeId?: string;
  /** The footer's key hints, their keys looked up in the overlay's scopes unless `hintScopes` says. */
  hints?: readonly HintSpec[];
  hintScopes?: readonly Scope[];
  /** Right of the hints: the footer's buttons. */
  actions?: ReactNode;
  /** Element to focus on open, by a selector inside it. */
  focusSelector?: string;
  component: string;
  screenLabel: string;
  /** Its size: width and height, as classes. */
  className?: string;
  children: ReactNode;
}

/**
 * A sheet (Help, Preferences, Keys, the welcome, the guide …): a header
 * with its title and Close, what it shows, and a footer naming its keys.
 * Esc closes it, as Close does.
 */
export function SheetDialog({
  overlay,
  when,
  title,
  heading = title,
  aside,
  tools,
  closeId,
  hints,
  hintScopes = overlayScopes(overlay),
  actions,
  focusSelector,
  component,
  screenLabel,
  className,
  children,
}: SheetDialogProps) {
  return (
    <DialogShell
      overlay={overlay}
      when={when}
      title={title}
      focusSelector={focusSelector}
      component={component}
      screenLabel={screenLabel}
      className={cn(
        'flex max-h-[calc(100vh-64px)] max-w-[calc(100vw-64px)] flex-col rounded-dialog border border-line bg-panel',
        className,
      )}
    >
      <div className="flex flex-none items-baseline gap-3 border-b border-line-subtle px-[22px] pt-5 pb-3.5">
        <span className="text-[17px] font-semibold">{heading}</span>
        {aside}
        <div className="flex-1" />
        {tools}
        <button
          id={closeId}
          type="button"
          onClick={closeDialog}
          className="px-1.5 py-px text-small text-fg-tertiary hover:text-fg"
        >
          Close {keyLabel('dialog.close')}
        </button>
      </div>
      {children}
      {hints && (
        <div className="flex flex-none items-center gap-2 border-t border-line-subtle px-[22px] py-2.5">
          <HintText hints={hints} scopes={hintScopes} className="min-w-0 flex-1 truncate text-fg-muted" />
          {actions}
        </div>
      )}
    </DialogShell>
  );
}
