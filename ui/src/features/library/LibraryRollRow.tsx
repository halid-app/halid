import { memo, useEffect, useMemo, useRef } from 'react';
import { runCommand } from '../../commands';
import { stripRowParts, stripThumb } from '../../domain/libraryLayout';
import type { FrameSummary, LibraryRoll } from '../../domain/rolls';
import { progressText, STATE_LABELS } from '../../domain/states';
import { cn } from '../../lib/cn';
import { keyLabel } from '../../keys/describe';
import { useKeymap } from '../../keys/keymap';
import { useApp } from '../../store/app';
import { Badge, Button, ButtonKey, RollNavigator, SelectionMarker } from '../../ui';
import { EdgeFades, useOutOfView } from './EdgeFades';
import { ThumbStrip } from './Thumbs';

// A state written, not only dimmed (NFR-ACC-01); the others' edge print stays the film's own.
const skippedEdge = (f: FrameSummary) => (f.state === 'skipped' ? STATE_LABELS.skipped : undefined);

interface LibraryRollRowProps {
  row: LibraryRoll;
  idx: number;
  selected: boolean;
  /** The frame `h` `l` marked on its strip, which `o` opens. */
  marked?: number;
  /** Just under its month's heading: the layout gives it less room above. */
  headed?: boolean;
  /** False while the list flings past: its thumbnails wait. */
  still?: boolean;
}

export const LibraryRollRow = memo(function LibraryRollRow({
  row,
  idx,
  selected,
  marked,
  headed = false,
  still = true,
}: LibraryRollRowProps) {
  useKeymap();
  const { setLibSel, openScan, markLibFrame } = useApp.getState();
  const { roll, frames, offline, info, format: F } = row;
  // Its pick.
  const scan = row.scan?.id;
  const variant = row.variant?.id;
  const thumb = stripThumb(F);
  const parts = stripRowParts({ format: F, tight: info.tight, headed });
  const note = roll.notes.split('\n')[0];
  const states = useMemo(() => frames.map((f) => f.state), [frames]);
  const [out, watchStrip] = useOutOfView();
  const name = useRef<HTMLButtonElement>(null);
  // The focused roll is the selected one: a key that moves the selection takes focus along from another roll.
  useEffect(() => {
    const focused = document.activeElement;
    if (selected && focused !== name.current && focused?.closest('[data-component="LibraryRollRow"]'))
      name.current?.focus({ preventScroll: true });
  }, [selected]);
  return (
    <div
      data-roll-row={idx}
      data-component="LibraryRollRow"
      aria-current={selected || undefined}
      onPointerDown={() => setLibSel(idx)}
      onFocus={() => setLibSel(idx)}
      style={{ paddingTop: parts.gap, paddingBottom: parts.below }}
    >
      {/* The line's words on one baseline, in the middle of its height: the selection's background is even round them. */}
      <div
        className={cn('flex min-w-0 items-center pr-6 pl-3', selected && 'bg-row-selected')}
        style={{ height: parts.header }}
      >
        <div className="flex min-w-0 flex-1 items-baseline gap-3">
          <SelectionMarker on={selected} />
          {/* A long name shortens, after the details: the progress and Locate… stay. */}
          <button
            ref={name}
            type="button"
            title={roll.name}
            onClick={(e) => {
              e.stopPropagation();
              runCommand('rollPage.open', { id: roll.id });
            }}
            className={cn(
              'min-w-0 flex-[0_1_auto] truncate p-0 text-subheading font-semibold hover:underline',
              selected ? 'text-fg' : 'text-fg-secondary',
            )}
          >
            {roll.name}
          </button>
          <span className="min-w-0 flex-[0_4_auto] truncate text-small text-fg-tertiary tabular-nums">{info.meta}</span>
          {roll.notes.trim() && (
            <span
              data-component="NoteLine"
              className="max-w-90 min-w-0 flex-[0_4_auto] truncate text-small text-fg-tertiary italic"
            >
              {note}
            </span>
          )}
          {offline && (
            <span className="flex flex-none items-center gap-2">
              <Badge>OFFLINE</Badge>
              <span className="text-small whitespace-nowrap text-fg-tertiary">{offline.text}</span>
              {offline.locate && (
                <Button
                  size="22"
                  onClick={(e) => {
                    e.stopPropagation();
                    runCommand('roll.locate', { id: roll.id });
                  }}
                >
                  Locate…
                  {selected && <ButtonKey>{keyLabel('library.locate')}</ButtonKey>}
                </Button>
              )}
            </span>
          )}
          <div className="flex-1" />
          {/* Review's ticks, a frame each: what's decided and where the roll stopped. */}
          <div
            className="w-40 flex-none self-center max-lg:hidden"
            title="One tick a frame, by strip: tall accepted, half corrected, low auto, hollow skipped"
          >
            <RollNavigator
              states={states}
              per={F.per}
              active={marked ?? -1}
              onGo={(i) => {
                setLibSel(idx);
                markLibFrame(roll.id, i);
              }}
              height={14}
            />
          </div>
          <span className="flex-none font-mono text-small whitespace-nowrap text-fg-secondary tabular-nums">
            {progressText(states)}
          </span>
        </div>
      </div>
      <div className={cn('relative', selected && 'bg-row-selected')} style={{ height: parts.lead + parts.strip }}>
        {/* It scrolls sideways by keys and the library's wheel, not as a scroller of its own (LibraryPage). */}
        <div
          ref={watchStrip}
          data-strip={roll.id}
          className="h-full overflow-hidden px-6"
          style={{ paddingTop: parts.lead }}
        >
          {scan && variant && (
            <ThumbStrip
              scan={scan}
              variant={variant}
              frames={frames}
              format={F}
              width={thumb.width}
              height={thumb.height}
              gap={thumb.gap}
              edgeRight={skippedEdge}
              still={still}
              className="align-top"
              active={marked}
              onFrameClick={(i) => void openScan(roll.id, i)}
            />
          )}
        </div>
        <EdgeFades out={out} on={selected ? 'selected' : 'app'} />
      </div>
    </div>
  );
});
