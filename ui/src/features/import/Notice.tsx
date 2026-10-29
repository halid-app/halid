import type { ReactNode } from 'react';

/** A non-blocking notice: "NOTICE", "SAME DAY". */
export function Notice({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div data-component="Notice" className="flex gap-3 rounded-control border border-line-strong bg-panel px-3.5 py-3">
      <span className="flex-none font-mono text-badge leading-[18px] font-semibold tracking-[.08em] text-fg">
        {label}
      </span>
      <span className="text-[12.5px] leading-normal text-pretty text-fg-secondary">{children}</span>
    </div>
  );
}
