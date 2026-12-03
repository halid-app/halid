import type { ReactNode } from 'react';
import type { StateProblem } from '../../backend/contract.gen';
import { REVEAL } from '../../domain/exportJobs';
import { stateProblemText } from '../../store/messages';
import { Button, CopyableText, VDivider } from '../../ui';

interface PageHeaderProps {
  backLabel: string;
  backKey?: string;
  onBack: () => void;
  title: ReactNode;
  children?: ReactNode;
}

export function PageHeader({ backLabel, backKey, onBack, title, children }: PageHeaderProps) {
  return (
    <div
      data-component="PageHeader"
      className="flex h-top-bar flex-none items-center gap-3.5 border-b border-line-subtle pr-6 pl-3"
    >
      {/* A header's buttons are clicked; their keys do the rest (SPEC FR-KEY-10). */}
      <Button variant="ghost" tabIndex={-1} onClick={onBack} className="px-2.5">
        ‹ {backLabel}
        {backKey && <span className="font-mono text-hint text-fg-tertiary">{backKey}</span>}
      </Button>
      <VDivider />
      {title}
      <div className="flex-1" />
      {children}
    </div>
  );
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
