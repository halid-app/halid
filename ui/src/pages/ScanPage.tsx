import { EditDeck, LightTable, ReviewBar, ReviewFocus, ReviewGrid, ScanHeader } from '../components/organisms';
import { ScreenLayout } from '../components/templates/ScreenLayout';
import { useApp } from '../store/app';
import { useCurRoll } from '../store/hooks';

/** Review (the scanning view) and Edit (`Z`), sharing one header. */
export function ScanPage() {
  const roll = useCurRoll();
  const detail = useApp((s) => s.screen === 'detail');
  const grid = useApp((s) => s.reviewMode === 'grid');
  const label = detail ? 'Edit frame' : roll.bw ? 'Review · B&W' : 'Review';
  return (
    <ScreenLayout label={label} header={<ScanHeader />} footer={detail ? <EditDeck /> : <ReviewBar />}>
      {detail ? <LightTable /> : grid ? <ReviewGrid /> : <ReviewFocus />}
    </ScreenLayout>
  );
}
