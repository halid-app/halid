import type { ReactNode } from 'react';
import type { StateProblem } from '../../backend/contract.gen';
import { stateProblemText } from '../../store/messages';
import { VDivider } from '../atoms';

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
    <div className="flex flex-none items-center gap-3.5 border-b border-line-subtle bg-well px-6 py-2.5">
      <span className="font-mono text-[10px] font-semibold tracking-[.1em] text-fg">SETTINGS CAN’T BE READ</span>
      <span className="font-mono text-[12.5px] text-fg-secondary">{path}</span>
      <span className="text-[12.5px] text-fg-muted">{stateProblemText(problem)}.</span>
      <div className="flex-1" />
      <button type="button" onClick={onShow} className={bannerButton}>
        Show in folder
      </button>
      {onStartOver && (
        <button type="button" onClick={onStartOver} className={bannerButton}>
          Start over…
        </button>
      )}
    </div>
  );
}

const bannerButton =
  'h-[26px] flex-none rounded-control border border-line-strong px-3 text-small text-fg hover:bg-press';

/** The roll page's banner while the roll's drive is disconnected. */
export function OfflineBanner({ path, onLocate }: { path: string; onLocate: () => void }) {
  return (
    <div className="flex flex-none items-center gap-3.5 border-b border-line-subtle bg-well px-6 py-2.5">
      <span className="font-mono text-[10px] font-semibold tracking-[.1em] text-fg">DRIVE NOT CONNECTED</span>
      <span className="font-mono text-[12.5px] text-fg-secondary">{path}</span>
      <span className="text-[12.5px] text-fg-muted">
        Showing cached thumbnails. Editing and export need the RAW files.
      </span>
      <div className="flex-1" />
      <button type="button" onClick={onLocate} className={bannerButton}>
        Locate…
      </button>
    </div>
  );
}
