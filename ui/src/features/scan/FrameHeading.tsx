import type { FrameView } from '../../backend/contract.gen';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { selectedCount } from '../../store/selection';
import { Badge } from '../../ui';
import { FrameNotes } from './FrameNotes';
import { StateBadge } from './StateBadge';

interface FrameHeadingProps {
  frame: FrameView;
  /** CHECK CROP among the notes (FrameNotes). */
  crop?: boolean;
  /** The number's own: Review's keeps its width as the number grows. */
  numberClassName?: string;
}

/** FRAME and the frame's number, its state, how many are selected, and its notes: what heads Review's bar and Edit's frame panel. */
export function FrameHeading({ frame, crop, numberClassName }: FrameHeadingProps) {
  const selected = useApp(selectedCount);
  return (
    <>
      <span className="font-mono text-label font-medium tracking-[.08em] text-fg-muted">FRAME</span>
      <span className={cn('font-mono text-readout-m leading-none font-medium text-fg', numberClassName)}>
        {frame.index}
      </span>
      <StateBadge edit={frame.edit} />
      {selected > 1 && (
        <Badge tone="info" data-part="selected">
          {selected} SELECTED
        </Badge>
      )}
      <FrameNotes frame={frame} crop={crop} />
    </>
  );
}
