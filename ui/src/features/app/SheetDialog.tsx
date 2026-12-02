import type { ReactNode } from 'react';
import { resolveHints, type HintSpec } from '../../keys/hints';
import { overlayScopes, type Scope } from '../../keys/scopes';
import { cn } from '../../lib/cn';
import { HintText } from '../../ui';
import { CloseButton, DialogShell, type OverlayTarget } from './Dialog';

type SheetDialogProps = OverlayTarget & {
  /** Open only while its data is there. */
  when?: boolean;
  /** Accessible title; also the heading, unless `heading` says otherwise. */
  title: string;
  heading?: ReactNode;
  aside?: ReactNode;
  tools?: ReactNode;
  /** Close's id, when Close is the overlay's primary element (Preferences). */
  closeId?: string;
  /** The footer's key hints, their keys looked up in the overlay's scopes unless `hintScopes` says. */
  hints?: readonly HintSpec[];
  hintScopes?: readonly Scope[];
  actions?: ReactNode;
  focusSelector?: string;
  component: string;
  screenLabel: string;
  className?: string;
  children: ReactNode;
};

/** The dialogs' one frame: the title and Close on top, the key hints left and the actions right below. Esc closes it, as Close does. */
export function SheetDialog({
  when,
  title,
  heading = title,
  aside,
  tools,
  closeId,
  hints,
  hintScopes,
  actions,
  focusSelector,
  component,
  screenLabel,
  className,
  children,
  ...target
}: SheetDialogProps) {
  return (
    <DialogShell
      {...target}
      when={when}
      title={title}
      focusSelector={focusSelector}
      component={component}
      screenLabel={screenLabel}
      className={cn('flex max-w-full flex-col rounded-dialog border border-line bg-panel', className)}
    >
      <div className="flex flex-none items-baseline gap-3 border-b border-line-subtle px-5.5 pt-5 pb-3.5">
        <span className="flex-none text-sheet-title font-semibold">{heading}</span>
        {aside}
        <div className="flex-1" />
        {tools}
        <CloseButton id={closeId} />
      </div>
      {children}
      {(hints || actions) && (
        <div className="flex flex-none items-center gap-2 border-t border-line-subtle px-5.5 py-2.5">
          {hints && (
            <HintText
              hints={resolveHints(hints, hintScopes ?? overlayScopes(target.overlay))}
              className="min-w-0 truncate text-fg-tertiary"
            />
          )}
          <div className="flex-1" />
          {actions}
        </div>
      )}
    </DialogShell>
  );
}
