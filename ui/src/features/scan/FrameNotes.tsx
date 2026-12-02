import type { FrameView } from '../../backend/contract.gen';
import { frameProblem } from '../../domain/problems';
import { checkCrop } from '../../domain/states';
import { Badge } from '../../ui';

type NotedFrame = Pick<FrameView, 'missing' | 'problem' | 'edit'>;

interface FrameNote {
  component: string;
  label: string;
  tip: string;
}

/** What a frame needs looked at, in words: RAW MISSING, CAN’T READ, CHECK CROP. */
export function frameNotes(frame: NotedFrame, crop = true): FrameNote[] {
  const problem = frame.problem && frameProblem(frame.problem);
  const notes: (FrameNote | false | null | undefined)[] = [
    // The RAW file isn't in its folder any more, nor found under another name (FR-DATA-07).
    frame.missing && {
      component: 'RawMissingNote',
      label: 'RAW MISSING',
      tip: 'The RAW file isn’t in the folder any more: the frame keeps its settings',
    },
    // CAN’T READ or NOT RENDERED: why the frame shows no picture (NFR-REL-03).
    problem && { component: 'FrameProblemNote', label: problem.label, tip: problem.text },
    // Detection wasn't sure where the frame lies on its capture (FR-GEO-01).
    crop &&
      checkCrop(frame.edit) && {
        component: 'CheckCropNote',
        label: 'CHECK CROP',
        tip: 'Frame detection wasn’t sure — check the corners',
      },
  ];
  return notes.filter((n): n is FrameNote => !!n);
}

interface FrameNotesProps {
  frame: NotedFrame;
  /** CHECK CROP too: Review's bar leaves it out, as the frame's caption just above says so. */
  crop?: boolean;
}

/** The notes beside a frame's state, each dashed, like a draft, and in words rather than colour. */
export function FrameNotes({ frame, crop = true }: FrameNotesProps) {
  return (
    <>
      {frameNotes(frame, crop).map((n) => (
        <Badge key={n.component} tone="fallback" size="note" data-component={n.component} title={n.tip}>
          {n.label}
        </Badge>
      ))}
    </>
  );
}
