/**
 * `CHECK CROP` (the handoff's `CheckCropNote`): detection wasn't sure where
 * the frame lies on its capture (FR-GEO-01). Dashed, like a draft, and in
 * words rather than colour.
 */
export function CheckCropNote() {
  return (
    <span
      data-component="CheckCropNote"
      title="Frame detection wasn’t sure — check the corners"
      className="inline-flex h-4 flex-none items-center rounded-badge border border-dashed border-fg px-[5px] font-mono text-[9px] leading-none font-semibold tracking-[.08em] text-fg"
    >
      CHECK CROP
    </span>
  );
}
