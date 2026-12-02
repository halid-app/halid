import type { FrameView } from '../../backend/contract.gen';
import { useApp } from '../../store/app';
import { selectedCount } from '../../store/selection';
import { Badge } from '../../ui';
import { FrameNotes } from './FrameNotes';
import { StateBadge } from './StateBadge';

/** What heads Edit's frame panel: the frame's number, state, the selection and its notes. */
export function FrameHeading({ frame }: { frame: FrameView }) {
  const selected = useApp(selectedCount);
  return (
    <>
      <span className="font-mono text-label font-medium tracking-[.08em] text-fg-muted">FRAME</span>
      <span className="font-mono text-readout-m leading-none font-medium text-fg">{frame.index}</span>
      <StateBadge edit={frame.edit} />
      {selected > 1 && (
        <Badge tone="info" data-part="selected">
          {selected} SELECTED
        </Badge>
      )}
      <FrameNotes frame={frame} />
    </>
  );
}
