import { useEffect, useRef, type ReactNode } from 'react';

interface ScreenLayoutProps {
  /** Matches the design prototype's screens. */
  label: string;
  header: ReactNode;
  banner?: ReactNode;
  footer?: ReactNode;
  children: ReactNode;
}

export function ScreenLayout({ label, header, banner, footer, children }: ScreenLayoutProps) {
  const view = useRef<HTMLDivElement>(null);
  // Focus starts in the view, not the header, unless the page put it somewhere (SPEC FR-KEY-10).
  useEffect(() => {
    if (document.activeElement === document.body) view.current?.focus({ preventScroll: true });
  }, [label]);
  return (
    <div data-screen-label={label} className="absolute inset-0 flex flex-col">
      {header}
      {banner}
      {/* Not a stop: a place for focus that takes no keys, so the page's keys still work. */}
      <div ref={view} tabIndex={-1} data-part="view-start" className="flex-none outline-none" />
      {children}
      {footer}
    </div>
  );
}
