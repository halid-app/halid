import { useMemo } from 'react';
import { fmt } from '../../domain/formats';
import { shotText } from '../../domain/dates';
import { sleeveRows } from '../../domain/libraryLayout';
import { libraryRowInfo } from '../../domain/rolls';
import { useWindowSize } from '../../hooks/useWindowSize';
import { keyLabel } from '../../keys/describe';
import { resolveHints, show, type HintSpec } from '../../keys/hints';
import { runCommand } from '../../commands';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { useLibList, usePick, useRoll } from '../../store/hooks';
import { Button, ButtonKey, HintText } from '../../ui';
import { Thumb } from './Thumbs';

const HINTS: HintSpec[] = [
  { keys: ['sleeve.previous', 'sleeve.next'], label: 'page' },
  show('sleeve.openRoll', 'roll page'),
  show('sleeve.openScan', 'scan'),
  show('sleeve.close', 'close'),
];

/** Sized from the window height so it always fits. */
export function SleeveOverlay() {
  const id = useApp((s) => s.sleeveOpen);
  const sort = useApp((s) => s.query.sort);
  const roll = useRoll(id);
  const pick = usePick(roll);
  const list = useLibList();
  const stockNamed = useData((d) => !!id && !!d.view?.stockNamed.includes(id));
  const cameraShown = useData((d) => !!id && !!d.view?.cameraShown.includes(id));
  const { w: W, h: H } = useWindowSize();
  const { closeSleeve, openScan } = useApp.getState();
  const info = useMemo(() => {
    if (!roll) return null;
    const i = list.findIndex((r) => r.id === roll.id);
    return libraryRowInfo(list, roll, Math.max(0, i), {
      sort,
      formatLabel: fmt(roll.format).label,
      shot: shotText(roll.shot),
      stockNamed,
      cameraShown,
    });
  }, [list, roll, sort, stockNamed, cameraShown]);
  if (!id || !roll || !info || !pick.scan || !pick.variant) return null;

  const F = fmt(roll.format);
  const { scan, variant } = pick;
  const rows = sleeveRows(pick.frames, F.per);
  const avail = H - 48 - 52 - 30 - 28;
  const frH = Math.max(30, (avail - 28 - (rows.length - 1) * 10 - rows.length * 22) / rows.length);
  const w = Math.round(Math.min(W - 80, frH * F.ar * F.per + (F.per - 1) * 5 + 12 + 28));
  const headerW = Math.round(Math.max(w, Math.min(W - 80, 620)));

  return (
    <div
      data-screen-label="Sleeve page"
      onClick={closeSleeve}
      className="absolute inset-0 z-40 flex flex-col items-center justify-center-safe gap-3.5 overflow-auto bg-black/86 p-6"
    >
      {/* On a panel of its own: the library shows faintly behind. */}
      <div
        data-component="SleeveHeader"
        className="flex max-w-full items-center gap-4 border border-line-card bg-raised px-3.5 py-2.5"
        style={{ width: headerW }}
      >
        <div className="flex min-w-0 flex-1 flex-col gap-0.75">
          <span className="truncate text-heading font-semibold">{roll.name}</span>
          <span className="truncate text-small text-fg-tertiary">{info.meta}</span>
        </div>
        <div className="flex flex-none gap-2">
          <Button
            size="28"
            className="text-small"
            onClick={(e) => {
              e.stopPropagation();
              runCommand('sleeve.openRoll');
            }}
          >
            Roll page
            <ButtonKey className="text-fg-tertiary opacity-100">{keyLabel('sleeve.openRoll')}</ButtonKey>
          </Button>
          <Button
            variant="primary"
            size="28"
            className="text-small"
            onClick={(e) => {
              e.stopPropagation();
              runCommand('sleeve.openScan');
            }}
          >
            Open scan
            <ButtonKey>{keyLabel('sleeve.openScan')}</ButtonKey>
          </Button>
        </div>
      </div>
      <div
        data-component="SleevePage"
        data-size="full"
        className="flex max-w-full flex-col gap-2.5 border border-selected bg-raised p-3.5"
        style={{ width: w }}
      >
        {rows.map((row, r) => (
          <div key={r} className="bg-film-base px-1.5 pt-1.5">
            <div className="flex gap-1.25">
              {row.frames.map(({ f }) => (
                <Thumb
                  key={f.id}
                  scan={scan.id}
                  variant={variant.id}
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
                <span key={f.id} className="flex-1 font-mono text-badge font-medium text-edge">
                  {f.index}
                </span>
              ))}
              {Array.from({ length: row.pads }, (_, z) => (
                <span key={`pad${z}`} className="flex-1" />
              ))}
            </div>
          </div>
        ))}
      </div>
      <HintText spaced hints={resolveHints(HINTS, ['sleeve'])} className="text-fg-faint" />
    </div>
  );
}
