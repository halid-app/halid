import type { ScanId } from '../../backend/contract.gen';
import { briefText, foundText, scanName } from '../../domain/relink';
import { findScan } from '../../domain/rolls';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { Badge, CopyableText } from '../../ui';
import { cancel, ConfirmDialog } from '../app/ConfirmDialog';

/** The scans' names, "Roll · Scan N", as the library has them now. */
function useScanNames() {
  const rolls = useData((d) => d.rolls);
  const setups = useData((d) => d.setups);
  const flats = useData((d) => d.flats);
  return (scan: ScanId) => scanName(Object.values(rolls), scan, setups, flats);
}

/** "Locate…" found the scan, and other offline scans where they moved with it (FR-LIB-11). */
export function RelinkNoticeDialog() {
  const relink = useApp((s) => s.relink);
  const rolls = useData((d) => d.rolls);
  const named = useScanNames();
  const pathOf = (scan: ScanId) => findScan(rolls, scan)?.entry.path;
  return (
    <ConfirmDialog
      overlay="relinkNotice"
      when={!!relink}
      title="Relinked"
      heading={<>{relink && rolls[relink.roll]?.name} is back online</>}
      badge={
        <Badge tone="bright" size="md">
          RELINKED
        </Badge>
      }
      text={foundText(relink?.others.length ?? 0)}
      width="w-[520px]"
      component="RelinkNotice"
      actions={[{ label: 'OK', command: 'relink.ok', primary: true }]}
    >
      <div className="flex flex-col gap-1.5 rounded-control border border-line-card px-3 py-2.5">
        {relink?.others.map((scan) => (
          <div key={scan} className="flex flex-col gap-0.5">
            <span className="text-[13px]">{named(scan)}</span>
            <span className="font-mono text-[11.5px] text-fg-tertiary">{pathOf(scan)}</span>
          </div>
        ))}
      </div>
    </ConfirmDialog>
  );
}

/** "Locate…" chose a folder that isn't this scan's: what was expected, and what it holds. */
export function RelinkErrorDialog() {
  const relink = useApp((s) => s.relink);
  const named = useScanNames();
  const refused = relink?.refused;
  return (
    <ConfirmDialog
      overlay="relinkError"
      when={!!refused}
      title="Not this scan"
      heading="This folder holds a different scan"
      badge={
        <Badge tone="fallback" size="md">
          NOT THIS SCAN
        </Badge>
      }
      width="w-[560px]"
      component="RelinkError"
      actions={[
        cancel(),
        { label: 'Import as a new scan instead', command: 'relink.importInstead', variant: 'outline' },
        { label: 'Choose another folder…', command: 'relink.another', primary: true },
      ]}
    >
      {refused && (
        <div className="grid grid-cols-[76px_minmax(0,1fr)] gap-x-3 gap-y-1.5 text-[12.5px] leading-normal">
          <span className="text-fg-tertiary">Expected</span>
          <span>{briefText(refused.expected, named)}</span>
          <span className="text-fg-tertiary">Found</span>
          <span>{briefText(refused.found, named)}</span>
          <span className="text-fg-tertiary">Folder</span>
          <CopyableText className="font-mono text-fg-secondary">{relink.path}</CopyableText>
        </div>
      )}
    </ConfirmDialog>
  );
}
