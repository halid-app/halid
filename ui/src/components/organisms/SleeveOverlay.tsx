import { useMemo } from 'react';
import { fmt } from '../../domain/formats';
import { shotText } from '../../domain/dates';
import { libraryRowInfo, pickFrames } from '../../domain/rolls';
import { useWindowSize } from '../../hooks/useWindowSize';
import { keyLabel } from '../../keys/describe';
import { resolveHints, show, type HintSpec } from '../../keys/hints';
import { runCommand } from '../../commands';
import { look, photoUrl } from '../../mock/preview';
import { useApp } from '../../store/app';
import { useLibList } from '../../store/hooks';
import { Button, ButtonKey, Frame } from '../atoms';
import { sleeveRows } from './SleevePage';

const HINTS: HintSpec[] = [
  { keys: ['sleeve.previous', 'sleeve.next'], label: 'page' },
  show('sleeve.openScan', 'scanning'),
  show('sleeve.openRoll', 'edit roll'),
  show('sleeve.close', 'close'),
];

/** The full-size sleeve page (Space or click), sized from the window height so it always fits. */
export function SleeveOverlay() {
  const id = useApp((s) => s.sleeveOpen);
  const sort = useApp((s) => s.sort);
  const roll = useApp((s) => s.rolls.find((r) => r.id === s.sleeveOpen));
  const list = useLibList();
  const { w: W, h: H } = useWindowSize();
  const { closeSleeve, openScan } = useApp.getState();
  const info = useMemo(() => {
    if (!roll) return null;
    const i = list.findIndex((r) => r.id === roll.id);
    return libraryRowInfo(list, roll, Math.max(0, i), sort, fmt(roll).label, shotText(roll));
  }, [list, roll, sort]);
  if (!id || !roll || !info) return null;

  const F = fmt(roll);
  const frames = pickFrames(roll);
  const rows = sleeveRows(frames, F.per);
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
      <div data-component="SleeveHeader" className="flex max-w-full items-center gap-4" style={{ width: headerW }}>
        <div className="flex min-w-0 flex-1 flex-col gap-[3px]">
          <span className="truncate text-heading font-semibold">{roll.name}</span>
          <span className="truncate text-small text-fg-tertiary">{info.meta}</span>
        </div>
        <div className="flex flex-none gap-2">
          <Button
            size="md"
            className="text-small"
            onClick={(e) => {
              e.stopPropagation();
              runCommand('sleeve.openRoll');
            }}
          >
            Edit roll
            <ButtonKey className="text-fg-tertiary opacity-100">{keyLabel('sleeve.openRoll')}</ButtonKey>
          </Button>
          <Button
            variant="primary"
            size="md"
            className="text-small"
            onClick={(e) => {
              e.stopPropagation();
              runCommand('sleeve.openScan');
            }}
          >
            Open scanning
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
            <div className="flex gap-[5px]">
              {row.frames.map(({ f, i }) => (
                <Frame
                  key={f.n}
                  src={photoUrl(roll, f)}
                  look={look(roll, f)}
                  aspect={F.ar}
                  className="flex-1"
                  onClick={(e) => {
                    e.stopPropagation();
                    openScan(roll.id, i);
                  }}
                />
              ))}
              {Array.from({ length: row.pads }, (_, z) => (
                <div key={`pad${z}`} className="flex-1" style={{ aspectRatio: F.ar }} />
              ))}
            </div>
            <div className="flex h-4 items-center gap-[5px]">
              {row.frames.map(({ f }) => (
                <span key={f.n} className="flex-1 font-mono text-badge font-medium text-edge">
                  {f.n}
                </span>
              ))}
              {Array.from({ length: row.pads }, (_, z) => (
                <span key={`pad${z}`} className="flex-1" />
              ))}
            </div>
          </div>
        ))}
      </div>
      <div className="flex gap-4 font-mono text-[10.5px] text-fg-faint">
        {resolveHints(HINTS, ['sleeve']).map((h) => (
          <span key={h.t}>
            {h.k} {h.t}
          </span>
        ))}
      </div>
    </div>
  );
}
