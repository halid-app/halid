import type { FrameView } from '../../backend/contract.gen';
import { checkCrop } from '../../domain/states';
import { CheckCropNote } from './CheckCropNote';
import { FrameProblemNote } from './FrameProblemNote';
import { RawMissingNote } from './RawMissingNote';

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
  return (
    <>
      {frame.missing && <RawMissingNote />}
      {frame.problem && <FrameProblemNote problem={frame.problem} />}
      {crop && checkCrop(frame.edit) && <CheckCropNote />}
    </>
  );
}
