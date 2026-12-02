import { useEffect } from 'react';
import { useConversionRows } from '../../controls/live';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { DetailControls } from '../controls/DetailControls';

const { showRollVariant } = useApp.getState();

/** The selected variant's conversion settings (FR-LIB-13), under its strip, its heading naming it. */
export function RollConversion() {
  const scan = useApp((s) => s.rowSel?.scan);
  const variant = useApp((s) => s.rowSel?.variant);
  const offline = useData((d) => !!scan && !!d.offline[scan]);
  const rows = useConversionRows();
  // Again once an offline scan is back: the core reads it then.
  useEffect(() => void showRollVariant(scan && variant ? { scan, variant } : null), [scan, variant, offline]);
  useEffect(() => () => void showRollVariant(null), []);
  if (!rows.length) return null;
  return (
    <div data-component="RollConversion" className="flex flex-col">
      <DetailControls rows={rows} className="pt-0.75 pr-1 pb-1 pl-0.75" />
    </div>
  );
}
