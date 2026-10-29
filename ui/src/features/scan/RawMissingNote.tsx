/**
 * `RAW MISSING`: the frame's RAW file isn't in its folder any more, nor
 * found under another name (FR-DATA-07). The frame keeps its settings and
 * shows as it last rendered. In words, like `CHECK CROP`.
 */
export function RawMissingNote() {
  return (
    <span
      data-component="RawMissingNote"
      title="The RAW file isn’t in the folder any more: the frame keeps its settings"
      className="inline-flex h-4 flex-none items-center rounded-badge border border-dashed border-fg px-[5px] font-mono text-[9px] leading-none font-semibold tracking-[.08em] text-fg"
    >
      RAW MISSING
    </span>
  );
}
