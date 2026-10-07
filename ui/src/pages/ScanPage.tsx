import { KeyHintLine } from '../components/molecules';
import {
  EditSidebar,
  LightTable,
  ModeBar,
  ReviewBar,
  ReviewFocus,
  ReviewGrid,
  ScanHeader,
} from '../components/organisms';
import { scanHints } from '../components/organisms/scanHints';
import { ScreenLayout } from '../components/templates/ScreenLayout';
import { useApp } from '../store/app';
import { useData } from '../store/data';

/** Edit's key-hint line, across the whole window: the sampler's keys while one is open. */
function EditHints() {
  const sampling = useApp((s) => s.sampling);
  // The hints follow the step convention and the Shift multiplier.
  useData((d) => d.preferences);
  return (
    <KeyHintLine
      buttons
      hints={scanHints(true, 'grid', sampling)}
      className="scrollbar-none gap-1.5 overflow-x-auto px-[18px]"
    />
  );
}

/** Review (the scanning view) and Edit (`Z`), sharing one header. */
export function ScanPage() {
  const bw = useData((d) => d.open?.variant.meta.filmType === 'bw');
  const detail = useApp((s) => s.screen === 'detail');
  const grid = useApp((s) => s.reviewMode === 'grid');
  const label = detail ? 'Edit frame' : bw ? 'Review · B&W' : 'Review';
  return (
    <ScreenLayout label={label} header={<ScanHeader />} footer={detail ? <EditHints /> : <ReviewBar />}>
      {detail ? (
        <div className="flex min-h-0 flex-1">
          <div className="flex min-h-0 min-w-0 flex-1 flex-col">
            <LightTable />
            <ModeBar />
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
