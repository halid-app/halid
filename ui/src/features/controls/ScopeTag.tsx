/** `ALL`: the control changes every frame of the scan's variant (the handoff's `ScopeTag`). */
export function ScopeTag() {
  return (
    <span
      data-component="ScopeTag"
      title="Changes every frame of this scan’s variant"
      className="flex-none rounded-badge border border-scope-tag-border px-[3px] py-0.5 font-mono text-[8.5px] leading-none font-semibold tracking-[.06em] text-scope-tag"
    >
      ALL
    </span>
  );
}
