import { countAccepted } from '../../domain/frames';
import type { Roll } from '../../domain/types';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { Badge, Button, ProgressBar, SectionLabel, SelectionMarker } from '../atoms';

/** The roll's scans and their variants (FR-VER-01…03), with the pick marked. */
export function ScanList({ roll }: { roll: Roll }) {
  const rowSel = useApp((s) => s.rowSel);
  const { setRowSel, openSelVariant, goImport, newVariant, setPick, askDelVar } = useApp.getState();
  return (
    <div data-component="ScanList" className="flex flex-col gap-3.5">
      <div className="flex items-baseline gap-2.5">
        <SectionLabel>SCANS</SectionLabel>
        <span className="font-mono text-[11px] text-fg-faint">↑↓ move · ↵ open · P set pick</span>
      </div>
      {roll.scans.map((sc, si) => {
        const n = sc.variants[0]?.frames.length ?? 0;
        return (
          <div key={sc.name + si} className="rounded-control border border-line-card">
            <div className="flex flex-wrap items-baseline gap-3 border-b border-line-subtle px-3.5 pt-3 pb-2.5">
              <span className="font-semibold">{sc.name}</span>
              <span className="font-mono text-small text-fg-secondary">{sc.date}</span>
              <span className="text-[12.5px] text-fg-tertiary">{sc.setup}</span>
              <div className="flex-1" />
              <Badge tone="info" size="inline" className={sc.flat ? 'text-fg-tertiary' : 'text-fg'}>
                {sc.flat ? 'FLAT-FIELD' : 'NO FLAT-FIELD'}
              </Badge>
              <span className="font-mono text-small text-fg-muted">{n} frames</span>
            </div>
            {sc.variants.map((v, vi) => {
              const isPick = roll.pick.s === si && roll.pick.v === vi;
              const selected = rowSel.s === si && rowSel.v === vi;
              const acc = countAccepted(v.frames);
              return (
                <div
                  key={v.name + vi}
                  onClick={() => setRowSel({ s: si, v: vi })}
                  onDoubleClick={() => {
                    setRowSel({ s: si, v: vi });
                    setTimeout(openSelVariant, 0);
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
        <Button onClick={openSelVariant}>Open</Button>
        <Button onClick={() => goImport('existing', roll.id)}>New scan…</Button>
        <Button onClick={newVariant}>New variant</Button>
        <Button onClick={setPick}>Set as pick P</Button>
        <Button variant="quiet" onClick={askDelVar}>
          Delete variant… ⌫
        </Button>
      </div>
    </div>
  );
}
