import type { ReactNode } from 'react';
import type { StateProblem } from '../../backend/contract.gen';
import { commandTitle, runCommand } from '../../commands';
import { REVEAL } from '../../domain/exportJobs';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { stateProblemText } from '../../store/messages';
import { Button, CopyableText } from '../../ui';

/** Every page's header: back, the page's readouts, `?` at the end; no lines between them, no boxes (§10). */
export function PageHeader({ back, component, children }: { back?: string; component?: string; children: ReactNode }) {
  return (
    <div
      data-component={component}
      className="flex h-header flex-none items-stretch overflow-hidden border-b border-line-subtle pr-3 text-control whitespace-nowrap text-fg-secondary"
    >
      {/* A header's buttons are clicked; their keys do the rest (SPEC FR-KEY-10). */}
      {back && (
        <button
          type="button"
          tabIndex={-1}
          title={`${back} (${keyLabel('nav.up')})`}
          onClick={() => runCommand('nav.up')}
          className="w-9 flex-none text-heading font-normal text-fg-secondary hover:text-fg focus-visible:focus-ring"
        >
          ‹
        </button>
      )}
      {children}
      <div className="flex flex-none items-center pl-3">
        <button
          type="button"
          tabIndex={-1}
          title={commandTitle('shortcuts.toggle')}
          onClick={() => runCommand('shortcuts.toggle')}
          className="size-6 font-mono text-small text-fg-tertiary hover:text-fg focus-visible:focus-ring"
        >
          {keyLabel('shortcuts.toggle')}
        </button>
      </div>
    </div>
  );
}

/** The header's buttons, after its readouts. */
export function HeaderActions({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cn('flex flex-none items-center gap-2 px-3', className)}>{children}</div>;
}

function Banner({
  label,
  path,
  text,
  actions,
}: {
  label: string;
  path: string;
  text: ReactNode;
  actions: readonly { label: string; run: () => void }[];
}) {
  return (
    <div className="flex flex-none items-center gap-3.5 border-b border-line-subtle bg-well px-6 py-2.5">
      <span className="font-mono text-micro font-semibold tracking-[.1em] text-fg">{label}</span>
      <CopyableText className="font-mono text-control text-fg-secondary">{path}</CopyableText>
      <span className="text-control text-fg-tertiary">{text}</span>
      <div className="flex-1" />
      {actions.map((a) => (
        <Button key={a.label} size="26" onClick={a.run}>
          {a.label}
        </Button>
      ))}
    </div>
  );
}

/** While a scan's saved settings can't be read (NFR-REL-02); damaged with no good copy, the scan can start over. */
export function UnreadableBanner({
  path,
  problem,
  onShow,
  onStartOver,
}: {
  path: string;
  problem: StateProblem;
  onShow: () => void;
  onStartOver?: () => void;
}) {
  return (
    <Banner
      label="SETTINGS CAN’T BE READ"
      path={path}
      text={<>{stateProblemText(problem)}.</>}
      actions={[{ label: REVEAL, run: onShow }, ...(onStartOver ? [{ label: 'Start over…', run: onStartOver }] : [])]}
    />
  );
}

export function OfflineBanner({ path, onLocate }: { path: string; onLocate: () => void }) {
  return (
    <Banner
      label="FOLDER NOT FOUND"
      path={path}
      text="Showing cached thumbnails. Editing and export need the RAW files."
      actions={[{ label: 'Locate…', run: onLocate }]}
    />
  );
}
