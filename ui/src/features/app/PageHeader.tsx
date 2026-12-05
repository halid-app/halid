import type { ReactNode } from 'react';
import type { GonePlace, StateProblem } from '../../backend/contract.gen';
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
  copyable = true,
  text,
  actions,
}: {
  label: string;
  path: string;
  copyable?: boolean;
  text: ReactNode;
  /** `keyed`: what it does has a key, so it's no `Tab` stop (FR-KEY-10). */
  actions: readonly { label: string; run: () => void; keyed?: boolean }[];
}) {
  const Path = copyable ? CopyableText : 'span';
  return (
    <div className="flex flex-none items-center gap-3.5 border-b border-line-subtle bg-well px-6 py-2.5">
      <span className="font-mono text-micro font-semibold tracking-[.1em] text-fg">{label}</span>
      <Path className="font-mono text-control text-fg-secondary">{path}</Path>
      <span className="text-control text-fg-tertiary">{text}</span>
      <div className="flex-1" />
      {actions.map((a) => (
        <Button key={a.label} size="26" tabIndex={a.keyed ? -1 : undefined} onClick={a.run}>
          {a.label}
        </Button>
      ))}
    </div>
  );
}

/** Rolls gone with one place, said once (FR-LIB-11): Locate… one, and the others that moved with it follow; ⇧L does it on any of them. */
export function GoneBanner({ place, onLocate }: { place: GonePlace; onLocate: () => void }) {
  const n = place.rolls.length;
  const rolls = `${n} ${n === 1 ? 'roll shows' : 'rolls show'} cached thumbnails.`;
  return (
    <Banner
      label={place.drive ? 'DRIVE NOT CONNECTED' : 'FOLDER NOT FOUND'}
      path={place.path}
      // A drive or a folder of rolls, not a scan's folder: the library selects no text, Select All included (NFR-PLAT-02).
      copyable={false}
      text={
        place.drive
          ? `${rolls} Connect it to edit and export them.`
          : `${rolls} Locate one, and the others that moved with it come back too.`
      }
      actions={[{ label: 'Locate…', run: onLocate, keyed: true }]}
    />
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
