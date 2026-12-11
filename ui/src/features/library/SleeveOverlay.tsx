import { useMemo, useState } from 'react';
import type { RollEntry, ScanId, VariantId } from '../../backend/contract.gen';
import { fmt } from '../../domain/formats';
import { shotText } from '../../domain/dates';
import { sleeveRows } from '../../domain/libraryLayout';
import { libraryRowInfo, type FrameSummary } from '../../domain/rolls';
import { STATE_LABELS } from '../../domain/states';
import { keyLabel } from '../../keys/describe';
import { resolveHints, show, type HintSpec } from '../../keys/hints';
import { runCommand } from '../../commands';
import { useInnerSize } from '../../lib/size';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { useLibList, usePick, useRoll } from '../../store/hooks';
import { Button, ButtonKey, HintText } from '../../ui';
import { DialogShell } from '../app/Dialog';
import { Thumb } from './Thumbs';

const HINTS: HintSpec[] = [
  { keys: ['sleeve.previous', 'sleeve.next'], label: 'page' },
  show('sleeve.openRoll', 'roll page'),
  show('sleeve.openScan', 'scan'),
  show('sleeve.close', 'close'),
];

/** A dialog, as Esc and focus go; the page is sized to the room left under its header. */
export function SleeveOverlay() {
  const id = useApp((s) => s.sleeveOpen);
  const sort = useApp((s) => s.query.sort);
  const roll = useRoll(id);
  const pick = usePick(roll);
  const list = useLibList();
  const stockNamed = useData((d) => !!id && !!d.view?.stockNamed.includes(id));
  const cameraShown = useData((d) => !!id && !!d.view?.cameraShown.includes(id));
  const dayPlace = useData((d) => (id ? d.view?.dayPlace[id] : undefined));
  const info = useMemo(() => {
    if (!roll) return null;
    const i = list.findIndex((r) => r.id === roll.id);
    return libraryRowInfo(list, roll, Math.max(0, i), {
      sort,
      formatLabel: fmt(roll.format).label,
      shot: shotText(roll.shot),
      stockNamed,
      cameraShown,
      dayPlace,
    });
  }, [list, roll, sort, stockNamed, cameraShown, dayPlace]);
  const { scan, variant, frames } = pick;

  return (
    <DialogShell
      open={!!roll && !!info && !!scan && !!variant}
      onClose={() => runCommand('sleeve.close')}
      focusId={IDS.sleevePage}
      title={roll?.name ?? 'Sleeve page'}
      component="SleeveOverlay"
      screenLabel="Sleeve page"
      backdrop="bg-black/86"
      // A click beside the page reaches the backdrop, and closes it.
      className="pointer-events-none flex size-full flex-col items-center gap-3.5"
    >
      {roll && info && scan && variant && (
        <FullPage roll={roll} meta={info.meta} scan={scan.id} variant={variant.id} frames={frames} />
      )}
    </DialogShell>
  );
}

interface FullPageProps {
  roll: RollEntry;
  meta: string;
  scan: ScanId;
  variant: VariantId;
  frames: FrameSummary[];
}

function FullPage({ roll, meta, scan, variant, frames }: FullPageProps) {
  const [area, setArea] = useState<HTMLDivElement | null>(null);
  const { width: W, height: H } = useInnerSize(area);
  const openScan = useApp.getState().openScan;
  const F = fmt(roll.format);
  const rows = sleeveRows(frames, F.per);
  // The page's own padding, its strips' gaps and their edge print: the rest is frames.
  const frH = Math.max(30, (H - 28 - (rows.length - 1) * 10 - rows.length * 22) / rows.length);
  const w = Math.round(Math.min(W, frH * F.ar * F.per + (F.per - 1) * 5 + 12 + 28));
  const headerW = Math.round(Math.max(w, Math.min(W, 620)));
  return (
    <>
      {/* On a panel of its own: the library shows faintly behind. */}
      <div
        data-component="SleeveHeader"
        className="pointer-events-auto flex max-w-full flex-none items-center gap-4 border border-line-card bg-raised px-3.5 py-2.5"
        style={{ width: headerW }}
      >
        <div className="flex min-w-0 flex-1 flex-col gap-0.75">
          <span className="truncate text-heading font-semibold">{roll.name}</span>
          <span className="truncate text-small text-fg-tertiary">{meta}</span>
        </div>
        <div className="flex flex-none gap-2">
          <Button size="28" className="text-small" onClick={() => runCommand('sleeve.openRoll')}>
            Roll page
            <ButtonKey className="text-fg-tertiary">{keyLabel('sleeve.openRoll')}</ButtonKey>
          </Button>
          <Button variant="primary" size="28" className="text-small" onClick={() => runCommand('sleeve.openScan')}>
            Open scan
            <ButtonKey>{keyLabel('sleeve.openScan')}</ButtonKey>
          </Button>
        </div>
      </div>
      {/* Not a Tab stop (Chromium makes a scroller one): focus is on the page in it. */}
      <div ref={setArea} tabIndex={-1} className="flex min-h-0 w-full flex-1 overflow-auto">
        <div
          id={IDS.sleevePage}
          tabIndex={0}
          role="region"
          aria-label="Sleeve page"
          data-component="SleevePage"
          data-size="full"
          className="pointer-events-auto m-auto flex max-w-full flex-col gap-2.5 border border-selected bg-raised p-3.5 outline-none"
          style={{ width: w }}
        >
          {rows.map((row, r) => (
            <div key={r} className="bg-film-base px-1.5 pt-1.5">
              <div className="flex gap-1.25">
                {row.frames.map(({ f }) => (
                  <Thumb
                    key={f.id}
                    scan={scan}
                    variant={variant}
                    frame={f}
                    aspect={F.ar}
                    className="flex-1"
                    onClick={(i) => void openScan(roll.id, i)}
                  />
                ))}
                {Array.from({ length: row.pads }, (_, z) => (
                  <div key={`pad${z}`} className="flex-1" style={{ aspectRatio: F.ar }} />
                ))}
              </div>
              <div className="flex h-4 items-center gap-1.25">
                {row.frames.map(({ f }) => (
                  <span key={f.id} className="flex flex-1 justify-between font-mono text-badge font-medium text-edge">
                    {f.state === 'skipped' ? <s>{f.index}</s> : f.index}
                    {f.state === 'skipped' && <span>{STATE_LABELS.skipped}</span>}
                  </span>
                ))}
                {Array.from({ length: row.pads }, (_, z) => (
                  <span key={`pad${z}`} className="flex-1" />
                ))}
              </div>
            </div>
          ))}
        </div>
      </div>
      <HintText spaced hints={resolveHints(HINTS, ['sleeve'])} className="flex-none text-fg-tertiary" />
    </>
  );
}
