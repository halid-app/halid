import type { ReactNode } from 'react';

/** An event and what can be done about it (SPEC §10), in the stack at the bottom right; it takes no focus. */
export function Toast({
  component,
  title,
  lines = [],
  children,
}: {
  component: string;
  title: string;
  lines?: readonly string[];
  children: ReactNode;
}) {
  return (
    <div
      data-component={component}
      role="status"
      className="flex w-toast max-w-full flex-col gap-1.25 rounded-control border border-line-popover bg-toast px-3.5 pt-3 pb-2.5 shadow-toast"
    >
      <span className="font-mono text-control wrap-anywhere text-fg tabular-nums">{title}</span>
      {lines.map((x) => (
        <span key={x} className="font-mono text-meta text-fg-secondary">
          {x}
        </span>
      ))}
      <div className="flex flex-wrap justify-end gap-1.5 pt-1">{children}</div>
    </div>
  );
}

/** Over the key-hint line, one above another. */
export function Toasts({ children }: { children: ReactNode }) {
  return (
    <div className="fixed right-4 bottom-queue-offset z-60 flex max-w-[calc(100%-(--spacing(8)))] flex-col items-end gap-2">
      {children}
    </div>
  );
}
