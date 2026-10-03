import { runCommand } from '../../commands';
import type { RollEntry } from '../../backend/contract.gen';
import type { ScanInfo } from '../../domain/rolls';
import { magnificationText } from '../../domain/setups';
import { countAccepted } from '../../domain/states';
import { keyLabel, keysText } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { Badge, Button, ProgressBar, SectionLabel, SelectionMarker } from '../atoms';

/** A scan's flat-field, as its card says it. */
const FLAT_BADGE = { flat: 'FLAT-FIELD', missing: 'FLAT-FIELD MISSING', none: 'NO FLAT-FIELD' } as const;

/** The roll's scans and their variants (FR-VER-01…03), with the pick marked. */
export function ScanList({ roll, scans }: { roll: RollEntry; scans: ScanInfo[] }) {
  const rowSel = useApp((s) => s.rowSel);
  const { setRowSel } = useApp.getState();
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
          <div key={sc.id} data-component="ScanCard" className="rounded-control border border-line-card">
            <div className="flex flex-wrap items-baseline gap-3 border-b border-line-subtle px-3.5 pt-3 pb-2.5">
              <span className="font-semibold">{sc.name}</span>
              <span className="font-mono text-small text-fg-secondary">{sc.date}</span>
              {sc.setup && (
                <span className="flex min-w-0 flex-col gap-0.5">
                  <span className="text-[12.5px] text-fg-soft">{sc.setup.name}</span>
                  <span className="text-[11.5px] text-fg-muted">
                    {[sc.setup.lens, magnificationText(sc.setup.magnification)].filter(Boolean).join(' · ')}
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
                <Button size="xs" onClick={() => void useApp.getState().locateFlat(sc.id, sc.name)}>
                  Locate…
                </Button>
              )}
              <span className="font-mono text-small text-fg-muted">{n} frames</span>
              <div className="flex basis-full gap-1.5 pt-0.5">
                <Button size="xs" onClick={() => useApp.getState().openSetups({ scan: sc.id, name: sc.name })}>
                  Change setup… {keyLabel('roll.changeSetup')}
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
                    'grid cursor-pointer grid-cols-[14px_minmax(0,1fr)_52px_140px_110px] items-center gap-2.5 px-3.5 py-2 hover:bg-row-hover',
                    selected ? 'bg-row-selected' : 'bg-transparent',
                  )}
                >
                  <SelectionMarker on={selected} />
                  <span className="text-body">{v.name}</span>
                  <span>
                    {isPick && (
                      <Badge tone="solid" size="inline">
                        PICK
                      </Badge>
                    )}
                  </span>
                  <ProgressBar value={n ? acc / n : 0} />
                  <span className="text-right font-mono text-small text-fg-secondary tabular-nums">
                    {acc}/{n} accepted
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
        <Button onClick={() => runCommand('roll.newVariant')}>New variant</Button>
        <Button onClick={() => runCommand('roll.setPick')}>Set as pick {keyLabel('roll.setPick')}</Button>
        <Button variant="quiet" onClick={() => runCommand('roll.deleteVariant')}>
          Delete variant… {keyLabel('roll.deleteVariant')}
        </Button>
      </div>
    </div>
  );
}
