import { runCommand } from '../../commands';
import type { RollEntry, ScanId } from '../../backend/contract.gen';
import { showMoment } from '../../domain/dates';
import { useBackendQuery } from '../../hooks/useBackendQuery';
import type { ScanInfo } from '../../domain/rolls';
import { magnificationText } from '../../domain/setups';
import { acceptedText, countAccepted } from '../../domain/states';
import { keyLabel, keysText } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { Badge, Button, ProgressBar, SectionLabel, SelectionMarker } from '../../ui';

/** A scan's flat-field, as its card says it. */
const FLAT_BADGE = { flat: 'FLAT-FIELD', missing: 'FLAT-FIELD MISSING', none: 'NO FLAT-FIELD' } as const;

/**
 * A scan's earlier settings, set aside by start over (FR-DATA-08): each
 * that can come back, newest first, with what it is and when it was last
 * saved.
 */
function EarlierSettingsRows({ scan }: { scan: ScanId }) {
  const earlier = useBackendQuery(
    { type: 'earlierSettings', scan },
    (r) => (r.type === 'earlierSettings' ? r.earlier : undefined),
    () => [],
  );
  const askBringBack = useApp.getState().askBringBack;
  return earlier?.value.map(({ name, settings }) =>
    settings.type === 'saved' ? (
      <div key={name} data-component="EarlierSettings" className="flex basis-full items-center gap-2.5 pt-0.5">
        <span className="font-mono text-[10px] font-semibold tracking-[.1em] text-fg-tertiary">EARLIER SETTINGS</span>
        <span className="min-w-0 truncate text-[12px] text-fg-muted">
          {[
            settings.scan.roll,
            `${settings.scan.files} frames`,
            settings.saved !== null && `last saved ${showMoment(settings.saved)}`,
          ]
            .filter(Boolean)
            .join(' · ')}
        </span>
        <Button size="22" onClick={() => void askBringBack(scan, name)}>
          Bring back…
        </Button>
      </div>
    ) : null,
  );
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
        <span className="font-mono text-[11px] text-fg-faint">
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
                  <span className="text-[12.5px] text-fg-soft">{sc.setup.name}</span>
                  <span className="text-[11.5px] text-fg-muted">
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
              <span className="font-mono text-small text-fg-muted">{n} frames</span>
              <div className="flex basis-full gap-1.5 pt-0.5">
                <Button size="22" onClick={() => useApp.getState().openSetups({ scan: sc.id, name: sc.name })}>
                  Change setup… {keyLabel('roll.changeSetup')}
                </Button>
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
                  Remove scan… {keyLabel('roll.removeScan')}
                </Button>
              </div>
              <EarlierSettingsRows scan={sc.id} />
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
                    'grid cursor-pointer grid-cols-[14px_minmax(0,1fr)_52px_140px_110px] items-center gap-2.5 px-3.5 py-2 hover:bg-row-hover',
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
                      className="h-6 w-full min-w-0 rounded-badge border border-accent bg-field px-1.5 text-[13px] outline-none"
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
          New from auto {keyLabel('roll.newVariantFromAuto')}
        </Button>
        <Button onClick={() => runCommand('roll.newVariant')}>Duplicate {keyLabel('roll.newVariant')}</Button>
        <Button onClick={() => runCommand('roll.rename')}>Rename {keyLabel('roll.rename')}</Button>
        <Button onClick={() => runCommand('roll.setPick')}>Set as pick {keyLabel('roll.setPick')}</Button>
        <Button variant="quiet" onClick={() => runCommand('roll.deleteVariant')}>
          Delete variant… {keyLabel('roll.deleteVariant')}
        </Button>
      </div>
    </div>
  );
}
