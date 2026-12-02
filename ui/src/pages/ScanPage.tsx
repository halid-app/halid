import { useState } from 'react';
import { helpHint } from '../keys/hints';
import { KeyHintLine, ScreenLayout } from '../ui';
import { StatusLine } from '../features/app/StatusLine';
import { EditSidebar } from '../features/scan/EditSidebar';
import { FrameLine } from '../features/scan/FrameLine';
import { LightTable } from '../features/scan/LightTable';
import { ModeBar } from '../features/scan/ModeBar';
import { ReviewBar } from '../features/scan/ReviewBar';
import { ReviewFocus } from '../features/scan/ReviewFocus';
import { ReviewGrid } from '../features/scan/ReviewGrid';
import { ScanHeader } from '../features/scan/ScanHeader';
import { scanHints } from '../features/scan/scanHints';
import { useApp } from '../store/app';
import { useData } from '../store/data';

/** Edit's key-hint line, across the whole window: a mode's keys while one is open. */
function EditHints() {
  const mode = useApp((s) => s.mode?.kind ?? null);
  // Lab's steps are keys, not controls: Tab has nowhere to go there, nor with the sidebar hidden.
  const controls = useApp((s) => !s.sidebar.hidden && s.detailTab !== 'Lab');
  // The hints follow the step convention and the Shift multiplier.
  useData((d) => d.preferences);
  return (
    <KeyHintLine
      buttons
      help={helpHint()}
      hints={scanHints(true, 'grid', mode, controls)}
      status={<StatusLine />}
      className="gap-1.5 px-4.5"
    />
  );
}

/** Review (the scanning view) and Edit (`Z`), sharing one header. */
export function ScanPage() {
  // The line under the light table, which the zoom's readout is drawn into.
  const [zoomSlot, setZoomSlot] = useState<HTMLDivElement | null>(null);
  const bw = useData((d) => d.open?.variant.meta.filmType === 'bw');
  const detail = useApp((s) => s.screen === 'detail');
  const grid = useApp((s) => s.reviewMode === 'grid');
  const label = detail ? 'Edit frame' : bw ? 'Review · B&W' : 'Review';
  return (
    <ScreenLayout label={label} header={<ScanHeader />} footer={detail ? <EditHints /> : <ReviewBar />}>
      {detail ? (
        <div className="flex min-h-0 flex-1">
          <div className="flex min-h-0 min-w-0 flex-1 flex-col">
            <LightTable zoomSlot={zoomSlot} />
            <ModeBar zoomSlot={setZoomSlot} />
            <FrameLine zoomSlot={setZoomSlot} />
          </div>
          <EditSidebar />
        </div>
      ) : grid ? (
        <ReviewGrid />
      ) : (
        <ReviewFocus />
      )}
    </ScreenLayout>
  );
}
