import type { ReactNode } from 'react';
import { runRef, type CommandRef } from '../../commands';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { IDS } from '../../store/dom';
import { Button } from '../atoms';
import type { ButtonProps } from '../atoms/Button';
import { DialogActions, DialogShell } from '../organisms/Dialog';

/**
 * One of a confirmation's buttons: a command, with its key beside it, as
 * ModeBar's are; or, for a button no key runs, what it does.
 */
export type DialogAction = {
  label: string;
  /** Ghost unless said; the primary action's is primary (orange), or confirm for a destructive one. */
  variant?: ButtonProps['variant'];
  /** The action ↵ runs: the overlay's primary element, focused as it opens. */
  primary?: boolean;
  disabled?: boolean;
} & ({ command: CommandRef } | { run: () => void });

/** Esc's button: the dialog closes, back to what it was opened over. */
export const cancel = (label = 'Cancel'): DialogAction => ({ label, command: 'dialog.close' });

interface ConfirmDialogProps {
  overlay: keyof typeof IDS.dialogPrimary;
  /** Open only while its data is there. */
  when?: boolean;
  /** Accessible title; also the heading, unless `heading` says otherwise. */
  title: string;
  heading?: ReactNode;
  /** Before the heading: RELINKED, NOT THIS SCAN. */
  badge?: ReactNode;
  /** Under the heading: where Paste's settings come from. */
  sub?: ReactNode;
  /** What it does, and what stays. */
  text?: ReactNode;
  /** Its width, a Tailwind class. */
  width?: string;
  /** Its data-component, for the tests: PasteDialog, UpdateDialog … */
  component?: string;
  screenLabel?: string;
  actions: readonly DialogAction[];
  /** Left of the buttons: Paste's keys. */
  footnote?: ReactNode;
  /** Between the text and the buttons: notes, lists, what was found. */
  children?: ReactNode;
}

/**
 * A confirmation (the handoff's dialogs): a heading, what it does, and its
 * buttons, each a command with its key, the primary one focused as it
 * opens. Esc closes it, as Cancel does.
 */
export function ConfirmDialog({
  overlay,
  when,
  title,
  heading = title,
  badge,
  sub,
  text,
  width = 'w-[480px]',
  component,
  screenLabel,
  actions,
  footnote,
  children,
}: ConfirmDialogProps) {
  const head = <span className="text-[16px] font-semibold">{heading}</span>;
  return (
    <DialogShell
      overlay={overlay}
      when={when}
      title={title}
      screenLabel={screenLabel}
      className={cn('max-w-full rounded-dialog border border-line bg-panel px-6 py-[22px]', width)}
    >
      <div data-component={component} className="flex flex-col gap-3">
        {badge ? (
          <span className="flex items-center gap-2.5">
            {badge}
            {head}
          </span>
        ) : sub ? (
          <span className="flex flex-col gap-1">
            {head}
            {sub}
          </span>
        ) : (
          head
        )}
        {text && <span className="leading-[1.55] text-pretty text-fg-secondary">{text}</span>}
        {children}
        <DialogActions className="pt-1.5">
          {footnote && (
            <>
              {footnote}
              <div className="flex-1" />
            </>
          )}
          {actions.map((a) => (
            <ActionButton key={a.label} action={a} id={a.primary ? IDS.dialogPrimary[overlay] : undefined} />
          ))}
        </DialogActions>
      </div>
    </DialogShell>
  );
}

function ActionButton({ action: a, id }: { action: DialogAction; id?: string }) {
  const variant = a.variant ?? (a.primary ? 'primary' : 'ghost');
  const keys = 'command' in a ? keyLabel(a.command) : '';
  return (
    <Button
      id={id}
      variant={variant}
      size="lg"
      disabled={a.disabled}
      className={cn(variant === 'ghost' && 'px-3', a.primary && 'focus:focus-ring')}
      onClick={() => ('command' in a ? runRef(a.command) : a.run())}
    >
      {keys ? `${a.label} ` : a.label}
      {keys}
    </Button>
  );
}

/** A line that matters more than the text: who becomes the pick, what's dropped. */
export const ConfirmNote = ({ children }: { children: ReactNode }) => (
  <span className="text-[12.5px] text-fg">{children}</span>
);
