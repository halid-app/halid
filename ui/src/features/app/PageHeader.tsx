import type { ReactNode } from 'react';
import type { StateProblem } from '../../backend/contract.gen';
import { REVEAL } from '../../domain/exportJobs';
import { stateProblemText } from '../../store/messages';
import { VDivider } from '../../ui';

interface PageHeaderProps {
  backLabel: string;
  backKey?: string;
  onBack: () => void;
  title: ReactNode;
  /** Right-aligned actions. */
  children?: ReactNode;
}

/** The 48px header of the roll page and import: ‹ back, a divider, the title, actions. */
export function PageHeader({ backLabel, backKey, onBack, title, children }: PageHeaderProps) {
  return (
    <div className="flex h-top-bar flex-none items-center gap-3.5 border-b border-line-subtle pr-6 pl-3">
      <button
        type="button"
        onClick={onBack}
        className="flex h-7 items-center gap-2 px-2.5 text-[12.5px] text-fg-secondary hover:text-fg"
      >
        ‹ {backLabel}
        {backKey && <span className="font-mono text-[10.5px] text-fg-faint">{backKey}</span>}
      </button>
      <VDivider />
      {title}
      <div className="flex-1" />
      {children}
    </div>
  );
}

/** A banner under the roll page's header: what's wrong, where, why, and what can be done about it. */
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
      <span className="font-mono text-[10px] font-semibold tracking-[.1em] text-fg">{label}</span>
      <span className="font-mono text-[12.5px] text-fg-secondary">{path}</span>
      <span className="text-[12.5px] text-fg-muted">{text}</span>
      <div className="flex-1" />
      {actions.map((a) => (
        <button
          key={a.label}
          type="button"
          onClick={a.run}
          className="h-[26px] flex-none rounded-control border border-line-strong px-3 text-small text-fg hover:bg-press"
        >
          {a.label}
        </button>
      ))}
    </div>
  );
}

/**
 * The roll page's banner while a scan's saved settings can't be read
 * (NFR-REL-02): why, and where they are. Damaged with no good copy, the scan
 * can start over (#224).
 */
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

/** The roll page's banner while the roll's drive is disconnected. */
export function OfflineBanner({ path, onLocate }: { path: string; onLocate: () => void }) {
  return (
    <Banner
      label="DRIVE NOT CONNECTED"
      path={path}
      text="Showing cached thumbnails. Editing and export need the RAW files."
      actions={[{ label: 'Locate…', run: onLocate }]}
    />
  );
}
