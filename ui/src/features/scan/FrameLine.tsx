import type { CSSProperties, Ref } from 'react';
import { runCommand } from '../../commands';
import { EFFECTS, formatEv, tryText } from '../../domain/exposure';
import { stateLabel } from '../../domain/states';
import { correctionCommand, correctionsText } from '../../domain/steps';
import { SURROUNDS } from '../../domain/types';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { useActive, useActiveHistogram, useFrame, useOpen } from '../../store/hooks';
import { selectedCount } from '../../store/selection';
import { underTable } from '../../store/zoom';
import { KeyCap } from '../../ui';
import { frameNotes } from './FrameNotes';
import { stateTip } from './StateBadge';

/** Text on the surround: neutral, as marks on a photo are, and outlined so it reads on any surround. */
export const onSurround: CSSProperties = {
  textShadow: '0 0 2px var(--color-on-photo-outline), 0 0 1px var(--color-on-photo-outline)',
};

interface Item {
  text: string;
  title?: string;
  component?: string;
  part?: string;
}

/** Edit's readout, on the line under the light table: on its surround, never on the picture (§10.2). */
export function FrameLine({ zoomSlot }: { zoomSlot: Ref<HTMLDivElement> }) {
  const shown = useApp((s) => underTable(s) === 'frame');
  const surround = useApp((s) => s.surroundEdit);
  const hidden = useApp((s) => s.sidebar.hidden);
  const selected = useApp(selectedCount);
  const frame = useFrame(useActive().id);
  const film = useOpen()?.variant.meta.filmType ?? 'c41';
  const { hist, verdict, rendered } = useActiveHistogram();
  if (!shown || !frame) return null;
  const steps = correctionsText(film, frame.steps);
  const hint = tryText(
    verdict,
    (r) =>
      `${keyLabel(correctionCommand(r.control, r.direction === 'increase' ? 1 : -1), ['edit'])} (${EFFECTS[r.effect]})`,
  );
  // What goes first stays longest: a narrow line drops items from its end, whole.
  const items: (Item | false | '')[] = [
    { text: `FRAME ${frame.index}` },
    { text: stateLabel(frame.edit), title: stateTip(frame.edit) },
    selected > 1 && { text: `${selected} SELECTED`, part: 'selected' },
    ...frameNotes(frame).map((n) => ({ text: n.label, title: n.tip, component: n.component })),
    frame.edit.geometry.corners?.origin === 'placed' && { text: 'CORNERS PLACED' },
    {
      text: `EV ${rendered ? formatEv(hist.ev) : '—'} ${verdict.word}`,
      title: verdict.text,
      component: 'ExposureReadout',
    },
    !!steps && { text: steps },
    !!hint && { text: hint, component: 'ExposureHint' },
  ];
  const shownItems = items.filter((i): i is Item => !!i);
  return (
    <div
      data-component="FrameLine"
      className="@container flex h-frame-line min-w-0 flex-none items-start gap-4 overflow-hidden px-4.5 font-mono text-small leading-5 font-medium whitespace-pre text-on-photo tabular-nums"
      style={{ background: SURROUNDS[surround].bg, ...onSurround }}
    >
      <div className="flex h-5 min-w-0 flex-1 flex-wrap gap-y-4 overflow-hidden">
        {shownItems.map((item, i) => (
          // The dot before an item goes with it.
          <span key={item.text}>
            {i > 0 && <span aria-hidden>{'  ·  '}</span>}
            <span data-component={item.component} data-part={item.part} title={item.title}>
              {item.text}
            </span>
          </span>
        ))}
      </div>
      {/* The zoom, from the light table (ZoomedFrame). */}
      <div ref={zoomSlot} className="flex flex-none empty:hidden" />
      {hidden && (
        <button
          type="button"
          title={`Show the sidebar · ${keyLabel('edit.toggleSidebar')}`}
          onClick={() => runCommand('edit.toggleSidebar')}
          className="flex h-5 flex-none items-center gap-1.5 tracking-[.08em] hover:underline"
        >
          <KeyCap>{keyLabel('edit.toggleSidebar')}</KeyCap>
          SIDEBAR
        </button>
      )}
    </div>
  );
}
