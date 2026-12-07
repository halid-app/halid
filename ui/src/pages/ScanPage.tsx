import { useMemo, useState } from 'react';
import { FILMSTRIP_MIN_WINDOW } from '../domain/filmstrip';
import { useWindowSize } from '../hooks/useWindowSize';
import { helpHint } from '../keys/hints';
import { KeyHintLine, ScreenLayout } from '../ui';
import { StatusLine } from '../features/app/StatusLine';
import { EditFilmstrip } from '../features/scan/EditFilmstrip';
import { EditSidebar } from '../features/scan/EditSidebar';
import { FrameLine } from '../features/scan/FrameLine';
import { LightTable } from '../features/scan/LightTable';
import { ModeBar } from '../features/scan/ModeBar';
import { ReviewBar } from '../features/scan/ReviewBar';
import { ReviewFocus } from '../features/scan/ReviewFocus';
import { ReviewGrid } from '../features/scan/ReviewGrid';
import { ScanHeader } from '../features/scan/ScanHeader';
import { scanHints } from '../features/scan/scanHints';
import { ZoomSlot } from '../features/scan/zoomSlot';
import { useApp } from '../store/app';
import { useData } from '../store/data';

/** Edit's key-hint line, across the whole window: a mode's keys while one is open. */
function EditHints() {
  const mode = useApp((s) => s.mode?.kind ?? null);
  // With the sidebar hidden, Tab has no controls to go to.
  const controls = useApp((s) => !s.sidebar.hidden);
  const film = useData((d) => d.open?.variant.meta.filmType);
  // The Lab tab's step buttons print their keys: the line names them only where they aren't on show.
  const steps = useApp((s) => s.sidebar.hidden || s.detailTab !== 'Lab');
  const filmstrip = useWindowSize().h >= FILMSTRIP_MIN_WINDOW;
  // The hints follow the step convention and the Shift multiplier.
  useData((d) => d.preferences);
  return (
    <KeyHintLine
      help={helpHint()}
      hints={scanHints(true, 'grid', mode, controls, 1, film, steps, filmstrip)}
      status={<StatusLine />}
    />
  );
}

/** Review (the scanning view) and Edit (`Z`), sharing one header. */
export function ScanPage() {
  const bw = useData((d) => d.open?.variant.meta.filmType === 'bw');
  const detail = useApp((s) => s.screen === 'detail');
  const grid = useApp((s) => s.reviewMode === 'grid');
  const label = detail ? 'Edit frame' : bw ? 'Review · B&W' : 'Review';
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  const [loadSlot, setLoadSlot] = useState<HTMLElement | null>(null);
  const zoomSlot = useMemo(() => ({ slot, loadSlot, setSlot, setLoadSlot }), [slot, loadSlot]);
  return (
    <ScreenLayout label={label} header={<ScanHeader />} footer={detail ? <EditHints /> : <ReviewBar />}>
      {detail ? (
        <ZoomSlot value={zoomSlot}>
          <div className="flex min-h-0 flex-1">
            <div className="flex min-h-0 min-w-0 flex-1 flex-col">
              <LightTable />
              <ModeBar />
              <FrameLine />
              <EditFilmstrip />
            </div>
            <EditSidebar />
          </div>
        </ZoomSlot>
      ) : grid ? (
        <ReviewGrid />
      ) : (
        <ReviewFocus />
      )}
    </ScreenLayout>
  );
}
