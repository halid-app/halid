import { showDay, showMoment } from '../../domain/dates';
import { useApp } from '../../store/app';
import { useCurRoll, useScans } from '../../store/hooks';
import { CopyableText } from '../../ui';
import { cancel, ConfirmDialog } from '../app/ConfirmDialog';

/**
 * "Bring back": a scan's earlier settings, set aside by start over, in place
 * of the ones it has (FR-DATA-08). Nothing is deleted.
 */
export function BringBackDialog() {
  const roll = useCurRoll();
  const scans = useScans(roll);
  const asked = useApp((s) => s.bringingBack);
  const scan = scans.find((sc) => sc.id === asked?.scan);
  const settings = asked?.earlier.settings;
  const brief = settings?.type === 'saved' ? settings : null;
  const details: [string, string][] = brief
    ? [
        ['Roll', brief.scan.roll ?? '—'],
        ['Frames', String(brief.scan.files)],
        ...(brief.scan.scanned ? [['Scanned', showDay(brief.scan.scanned)] as [string, string]] : []),
        ...(brief.saved !== null ? [['Last saved', showMoment(brief.saved)] as [string, string]] : []),
      ]
    : [];
  return (
    <ConfirmDialog
      overlay="bringBack"
      when={!!scan && !!brief}
      title={`Bring back ${scan?.name}’s earlier settings`}
      heading={<>Bring back {scan?.name}’s earlier settings?</>}
      text={
        <>
          The settings it has now are moved aside, beside its RAW files, and these come back: the roll they were for,
          every frame’s corrections and states, and its variants. Nothing is deleted, so the ones it has now can come
          back the same way.
        </>
      }
      width="w-[560px]"
      component="BringBackDialog"
      actions={[cancel(), { label: 'Bring back', command: 'bringBack.confirm', primary: true }]}
    >
      <div className="grid grid-cols-[88px_minmax(0,1fr)] gap-x-3 gap-y-1.5 text-[12.5px] leading-normal">
        {details.map(([k, v]) => (
          <span key={k} className="contents">
            <span className="text-fg-tertiary">{k}</span>
            <span>{v}</span>
          </span>
        ))}
        <span className="text-fg-tertiary">Kept as</span>
        <CopyableText className="font-mono text-fg-secondary">
          {scan?.entry.path}/.halid.{asked?.earlier.name}
        </CopyableText>
      </div>
    </ConfirmDialog>
  );
}
