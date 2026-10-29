import type { FrameView } from '../../backend/contract.gen';
import { checkCrop } from '../../domain/states';
import { CheckCropNote, FrameProblemNote, RawMissingNote } from '../atoms';

interface FrameNotesProps {
  frame: Pick<FrameView, 'missing' | 'problem' | 'edit'>;
  /** CHECK CROP too, when detection was unsure of its corners; Review's bar leaves it out. */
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
