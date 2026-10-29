import type { FrameView } from '../../backend/contract.gen';
import { frameProblem } from '../../domain/problems';
import { checkCrop } from '../../domain/states';
import { Badge } from '../../ui';

interface FrameNotesProps {
  frame: Pick<FrameView, 'missing' | 'problem' | 'edit'>;
  /**
   * CHECK CROP too, when detection was unsure of its corners. Review's bar
   * leaves it out: the frame's caption just above says so, as the handoff
   * has it (in Overview, Strip and Single's captions, and Edit's frame panel).
   */
  crop?: boolean;
}

/** What a frame needs looked at, in words beside its state: RAW MISSING, CAN’T READ, CHECK CROP. */
export function FrameNotes({ frame, crop = true }: FrameNotesProps) {
  const problem = frame.problem && frameProblem(frame.problem);
  return (
    <>
      {/* The RAW file isn't in its folder any more, nor found under another name (FR-DATA-07). */}
      {frame.missing && (
        <Note
          component="RawMissingNote"
          title="The RAW file isn’t in the folder any more: the frame keeps its settings"
        >
          RAW MISSING
        </Note>
      )}
      {/* CAN’T READ or NOT RENDERED: why the frame shows no picture (NFR-REL-03). */}
      {problem && (
        <Note component="FrameProblemNote" title={problem.text}>
          {problem.label}
        </Note>
      )}
      {/* Detection wasn't sure where the frame lies on its capture (FR-GEO-01). */}
      {crop && checkCrop(frame.edit) && (
        <Note component="CheckCropNote" title="Frame detection wasn’t sure — check the corners">
          CHECK CROP
        </Note>
      )}
    </>
  );
}

/** A note: dashed, like a draft, and in words rather than colour. */
function Note({ component, title, children }: { component: string; title: string; children: string }) {
  return (
    <Badge tone="fallback" size="note" data-component={component} title={title}>
      {children}
    </Badge>
  );
}
