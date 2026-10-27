import { Dialog as RD } from 'radix-ui';
import type { ReactNode } from 'react';
import type { Scope } from '../../keys/scopes';
import { cn } from '../../lib/cn';

interface DialogShellProps {
  open: boolean;
  onClose: () => void;
  /** Accessible title; also rendered unless `children` render their own. */
  title: string;
  /** Element to focus on open: the main button (handoff: dialogs), by id or by a selector inside it. */
  focusId: string;
  focusSelector?: string;
  component?:
    | 'Dialog'
    | 'ShortcutSheet'
    | 'CommandPalette'
    | 'PreferencesSheet'
    | 'KeymapDialog'
    | 'HelpSheet'
    | 'FlatFieldGuide'
    | 'WelcomeDialog'
    | 'LicencesDialog'
    | 'WhatsNewDialog'
    | 'SetupLibrary'
    | 'RecipeLibrary'
    | 'PresetLibrary'
    | 'ExportQueue';
  /** Key bindings that apply while focus is inside (the palette's own keys). */
  keyScope?: Scope;
  screenLabel?: string;
  backdrop?: string;
  /** Centred (dialogs), 14vh from the top (palette), or bottom right, over the export indicator (the queue). */
  placement?: 'center' | 'top' | 'corner';
  className?: string;
  children: ReactNode;
}

/**
 * Modal shell on Radix Dialog: focus trap, portal and aria. Esc belongs to
 * the key map (src/keys), where the dialog scope closes it, so Radix's own
 * Esc handling is switched off.
 */
export function DialogShell({
  open,
  onClose,
  title,
  focusId,
  focusSelector,
  component = 'Dialog',
  keyScope,
  screenLabel,
  backdrop = 'bg-black/78',
  placement = 'center',
  className,
  children,
}: DialogShellProps) {
  return (
    <RD.Root open={open} onOpenChange={(o) => !o && onClose()}>
      <RD.Portal>
        {/* Content sits inside the overlay so flexbox centres it on whole pixels. */}
        <RD.Overlay
          data-screen-label={screenLabel}
          className={cn(
            'fixed inset-0 z-50 flex justify-center',
            placement === 'center' && 'items-center p-8',
            placement === 'top' && 'items-start pt-[14vh]',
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
              const inside =
                focusSelector && e.currentTarget instanceof Element && e.currentTarget.querySelector(focusSelector);
              (inside instanceof HTMLElement ? inside : document.getElementById(focusId))?.focus();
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

/** Buttons row at the foot of a confirmation dialog. */
export const DialogActions = ({ children, className }: { children: ReactNode; className?: string }) => (
  <div className={cn('flex justify-end gap-2', className)}>{children}</div>
);
