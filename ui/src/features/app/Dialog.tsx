import { Dialog as RD } from 'radix-ui';
import type { ReactNode } from 'react';
import { runCommand } from '../../commands';
import { keyLabel } from '../../keys/describe';
import type { Scope } from '../../keys/scopes';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { giveFocus, IDS } from '../../store/dom';
import { hideTip } from '../../store/tip';
import type { OverlayId } from '../../store/overlays';
import { Button, ButtonKey } from '../../ui';

/** Close the overlay on show, as Esc does: back to what it was opened over. */
export const closeDialog = () => runCommand('dialog.close');

interface ShellProps {
  title: string;
  /** Element to focus on open, by a selector inside it, before `focusId`. */
  focusSelector?: string;
  /** Its data-component: the component's name, or Dialog for a confirmation. */
  component?: string;
  /** Key bindings that apply while focus is inside (the palette's own keys). */
  keyScope?: Scope;
  screenLabel?: string;
  backdrop?: string;
  /** Centred (dialogs), 14vh from the top and above the key-hint line (palette), or bottom right over the export indicator (the queue). */
  placement?: 'center' | 'top' | 'corner';
  className?: string;
  children: ReactNode;
}

type Primary = keyof typeof IDS.dialogPrimary;

/** Which overlay, and where its focus starts: its main element, unless `focusId` says. */
export type OverlayTarget =
  { overlay: Primary; focusId?: string } | { overlay: Exclude<OverlayId, Primary>; focusId: string };

/** An overlay (store/overlays.ts): open while it's on show and `when` its data is there. */
type OverlayProps = ShellProps & { when?: boolean } & OverlayTarget;

/** A modal that isn't an overlay (the command palette): its owner opens and closes it. */
type OwnProps = ShellProps & { overlay?: never; open: boolean; onClose: () => void; focusId: string };

const primary: Partial<Record<OverlayId, string>> = IDS.dialogPrimary;

/** Where focus was before the first of the dialogs on show opened: it goes back there once they have all closed. */
let returnTo: HTMLElement | null = null;

/** Radix's own Esc handling is off: Esc belongs to the key map, whose dialog scope closes it. */
export function DialogShell(props: OverlayProps | OwnProps) {
  const {
    title,
    focusSelector,
    component = 'Dialog',
    keyScope,
    screenLabel,
    backdrop = 'bg-black/78',
    placement = 'center',
    className,
    children,
  } = props;
  const onShow = useApp((s) => !!props.overlay && s.overlay === props.overlay);
  const { open, onClose, focusId } = props.overlay
    ? {
        open: onShow && (props.when ?? true),
        onClose: closeDialog,
        focusId: props.focusId ?? primary[props.overlay] ?? '',
      }
    : props;
  return (
    <RD.Root open={open} onOpenChange={(o) => !o && onClose()}>
      <RD.Portal>
        {/* Content sits inside the overlay so flexbox centres it on whole pixels. */}
        <RD.Overlay
          data-screen-label={screenLabel}
          className={cn(
            'fixed inset-0 z-50 flex justify-center',
            placement === 'center' && 'items-center p-8',
            placement === 'top' && 'items-start pt-[14vh] pb-hint-line',
            placement === 'corner' && 'items-end justify-end pt-14 pr-4 pb-queue-offset pl-4',
            backdrop,
          )}
        >
          <RD.Content
            data-dlg="1"
            data-component={component}
            data-key-scope={keyScope}
            aria-describedby={undefined}
            onEscapeKeyDown={(e) => e.preventDefault()}
            onOpenAutoFocus={(e) => {
              e.preventDefault();
              // Over another dialog, or in place of one (focus is on the body by then), the first one's is kept.
              const was = document.activeElement;
              if (was instanceof HTMLElement && was !== document.body && !was.closest('[data-dlg]')) returnTo = was;
              const inside =
                focusSelector && e.currentTarget instanceof Element && e.currentTarget.querySelector(focusSelector);
              const start = inside instanceof HTMLElement ? inside : document.getElementById(focusId);
              if (start) giveFocus(start);
              // A tip is for focus the person moves, not the focus a dialog gives itself.
              hideTip();
            }}
            // Radix gives focus back only to a Dialog.Trigger, and overlays open from the store (SPEC §7.4).
            onCloseAutoFocus={(e) => {
              e.preventDefault();
              // One opened in its place keeps its own.
              if (document.querySelector('[data-dlg]')) return;
              const to = returnTo;
              returnTo = null;
              if (to?.isConnected) to.focus({ preventScroll: true });
              hideTip();
            }}
            className={cn('max-h-full text-body text-fg outline-none', className)}
          >
            <RD.Title className="sr-only">{title}</RD.Title>
            {children}
          </RD.Content>
        </RD.Overlay>
      </RD.Portal>
    </RD.Root>
  );
}

/** Close, as Esc: the one form of it, at the top right of every dialog that has no Cancel. */
export const CloseButton = ({ id }: { id?: string }) => (
  <Button id={id} variant="text" size="inline" onClick={closeDialog}>
    Close <ButtonKey>{keyLabel('dialog.close')}</ButtonKey>
  </Button>
);

export const DialogActions = ({ children, className }: { children: ReactNode; className?: string }) => (
  <div className={cn('flex justify-end gap-2', className)}>{children}</div>
);
