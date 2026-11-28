import { runCommand } from '../../commands';
import type { RollEntry, ScanId } from '../../backend/contract.gen';
import { showMoment, showSavedDay } from '../../domain/dates';
import { useBackendQuery } from '../../hooks/useBackendQuery';
import type { ScanInfo } from '../../domain/rolls';
import { magnificationText } from '../../domain/setups';
import { acceptedText, countAccepted } from '../../domain/states';
import { keyLabel, keysText } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { Badge, Button, ButtonKey, ProgressBar, SectionLabel, SelectionMarker } from '../../ui';

const FLAT_BADGE = { flat: 'FLAT-FIELD', missing: 'FLAT-FIELD MISSING', none: 'NO FLAT-FIELD' } as const;

/** A button for each of a scan's earlier settings, set aside by start over (FR-DATA-08): the dialog says what they are. */
function BringBackButtons({ scan }: { scan: ScanId }) {
  const earlier = useBackendQuery(
    { type: 'earlierSettings', scan },
    (r) => (r.type === 'earlierSettings' ? r.earlier : undefined),
    () => [],
  );
  const askBringBack = useApp.getState().askBringBack;
  const saved = (earlier?.value ?? []).flatMap(({ name, settings }) =>
    settings.type === 'saved' ? [{ name, at: settings.saved }] : [],
  );
  // The day says which; the time too when two were set aside the same day.
  const day = (at: number | null) => (at === null ? null : showSavedDay(at));
  const label = ({ at }: { at: number | null }) => {
    if (at === null) return 'Bring back earlier settings…';
    const twice = saved.filter((o) => day(o.at) === day(at)).length > 1;
    return `Bring back settings from ${twice ? showMoment(at) : day(at)}…`;
  };
  return saved.map((s) => (
    <Button key={s.name} size="22" data-component="EarlierSettings" onClick={() => void askBringBack(scan, s.name)}>
      {label(s)}
    </Button>
  ));
}

/** The roll's scans and their variants (FR-VER-01…03), with the pick marked. */
export function ScanList({ roll, scans }: { roll: RollEntry; scans: ScanInfo[] }) {
  const rowSel = useApp((s) => s.rowSel);
  const renaming = useApp((s) => s.renaming);
  const { setRowSel, setRenameText, commitRename } = useApp.getState();
  const open = () => runCommand('roll.openVariant');
  return (
    <div data-component="ScanList" className="flex flex-col gap-3.5">
      <div className="flex items-baseline gap-2.5">
        <SectionLabel>SCANS</SectionLabel>
        <span className="font-mono text-caption text-fg-tertiary">
          {keysText(['roll.up', 'roll.down'], { family: 'named', separator: '' })} move · {keyLabel('roll.openVariant')}{' '}
          open · {keyLabel('roll.setPick')} set pick
        </span>
      </div>
      {scans.map((sc) => {
        const n = sc.frames.length;
        return (
          <div
            key={sc.id}
            data-component="ScanCard"
            className={cn('rounded-control border', rowSel?.scan === sc.id ? 'border-line-strong' : 'border-line-card')}
          >
            <div className="flex flex-wrap items-baseline gap-3 border-b border-line-subtle px-3.5 pt-3 pb-2.5">
              <span className="font-semibold">{sc.name}</span>
              <span className="font-mono text-small text-fg-secondary">{sc.date}</span>
              {sc.setup && (
                <span className="flex min-w-0 flex-col gap-0.5">
                  <span className="text-control text-fg-soft">{sc.setup.name}</span>
                  <span className="text-meta text-fg-tertiary">
                    {[sc.setup.lens, magnificationText(sc.setup.magnification), sc.setup.mirrored && 'mirrored']
                      .filter(Boolean)
                      .join(' · ')}
                    {sc.removed && ' · its own copy · removed from the library'}
                  </span>
                </span>
              )}
              <div className="flex-1" />
              <Badge
                tone={sc.flat === 'missing' ? 'bright' : 'info'}
                size="inline"
                className={sc.flat === 'flat' ? 'text-fg-tertiary' : sc.flat === 'none' ? 'text-fg' : undefined}
              >
                {FLAT_BADGE[sc.flat]}
              </Badge>
              {sc.flat === 'missing' && (
                <Button size="22" onClick={() => void useApp.getState().locateFlat(sc.id, sc.name)}>
                  Locate…
                </Button>
              )}
              <span className="font-mono text-small text-fg-tertiary">{n} frames</span>
              <div className="flex basis-full gap-1.5 pt-0.5">
                <Button size="22" onClick={() => useApp.getState().openSetups({ scan: sc.id, name: sc.name })}>
                  Change setup… <ButtonKey>{keyLabel('roll.changeSetup')}</ButtonKey>
                </Button>
                <BringBackButtons scan={sc.id} />
                <Button
                  size="22"
                  variant="quiet"
                  onClick={() => {
                    // This scan's, whichever of its variants was selected.
                    if (rowSel?.scan !== sc.id && sc.variants[0])
                      setRowSel({ scan: sc.id, variant: sc.variants[0].id });
                    runCommand('roll.removeScan');
                  }}
                >
                  Remove scan… <ButtonKey>{keyLabel('roll.removeScan')}</ButtonKey>
                </Button>
              </div>
            </div>
            {sc.variants.map((v) => {
              const ref = { scan: sc.id, variant: v.id };
              const isPick = roll.pick?.scan === sc.id && roll.pick.variant === v.id;
              const selected = rowSel?.scan === sc.id && rowSel.variant === v.id;
              const acc = countAccepted(v.states);
              return (
                <div
                  key={v.id}
                  onClick={() => setRowSel(ref)}
                  onDoubleClick={() => {
                    setRowSel(ref);
                    setTimeout(open, 0);
                  }}
                  className={cn(
                    'grid cursor-pointer grid-cols-[--spacing(3.5)_minmax(0,1fr)_--spacing(13)_--spacing(35)_--spacing(27.5)] items-center gap-2.5 px-3.5 py-2 hover:bg-row-hover',
                    selected ? 'bg-row-selected' : 'bg-transparent',
                  )}
                >
                  <SelectionMarker on={selected} />
                  {renaming?.scan === sc.id && renaming.variant === v.id ? (
                    <input
                      id={IDS.renameInput}
                      data-component="InlineRename"
                      data-key-scope="rename"
                      aria-label="Variant name"
                      value={renaming.text}
                      onChange={(e) => setRenameText(e.target.value)}
                      onBlur={() => void commitRename()}
                      onClick={(e) => e.stopPropagation()}
                      className="h-6 w-full min-w-0 rounded-badge border border-accent bg-field px-1.5 text-body outline-none"
                    />
                  ) : (
                    <span className="text-body">{v.name}</span>
                  )}
                  <span>
                    {isPick && (
                      <Badge tone="solid" size="inline">
                        PICK
                      </Badge>
                    )}
                  </span>
                  <ProgressBar value={n ? acc / n : 0} />
                  <span className="text-right font-mono text-small text-fg-secondary tabular-nums">
                    {acceptedText(v.states, n)}
                  </span>
                </div>
              );
            })}
          </div>
        );
      })}
      <div className="flex flex-wrap gap-2">
        <Button onClick={open}>Open</Button>
        <Button onClick={() => runCommand('roll.newScan')}>New scan…</Button>
        <Button onClick={() => runCommand('roll.newVariantFromAuto')}>
          New from auto <ButtonKey>{keyLabel('roll.newVariantFromAuto')}</ButtonKey>
        </Button>
        <Button onClick={() => runCommand('roll.newVariant')}>
          Duplicate <ButtonKey>{keyLabel('roll.newVariant')}</ButtonKey>
        </Button>
        <Button onClick={() => runCommand('roll.rename')}>
          Rename <ButtonKey>{keyLabel('roll.rename')}</ButtonKey>
        </Button>
        <Button onClick={() => runCommand('roll.setPick')}>
          Set as pick <ButtonKey>{keyLabel('roll.setPick')}</ButtonKey>
        </Button>
        <Button variant="quiet" onClick={() => runCommand('roll.deleteVariant')}>
          Delete variant… <ButtonKey>{keyLabel('roll.deleteVariant')}</ButtonKey>
        </Button>
      </div>
    </div>
  );
}
