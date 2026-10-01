/** "3 JUL 2026 · 2 ROLLS": groups rolls shot on the same day. */
export function DayHeading({ children }: { children: string }) {
  return (
    <div
      data-component="DayHeading"
      className="flex items-center gap-3 pt-[22px] pr-6 pl-9 font-mono text-[10px] font-semibold tracking-[.14em] text-fg-muted"
    >
      <span>{children}</span>
      <div className="h-px flex-1 bg-line-subtle" />
    </div>
  );
}
