import type { FrameProblem } from '../../backend/contract.gen';
import { frameProblem } from '../../domain/problems';

/**
 * `CAN’T READ` or `NOT RENDERED`: why the frame shows no picture
 * (NFR-REL-03), its reason in the tooltip. In words, like `RAW MISSING`.
 */
export function FrameProblemNote({ problem }: { problem: FrameProblem }) {
  const { label, text } = frameProblem(problem);
  return (
    <span
      data-component="FrameProblemNote"
      title={text}
      className="inline-flex h-4 flex-none items-center rounded-badge border border-dashed border-fg px-[5px] font-mono text-[9px] leading-none font-semibold tracking-[.08em] text-fg"
    >
      {label}
    </span>
  );
}
