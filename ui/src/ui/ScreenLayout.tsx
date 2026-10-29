import type { ReactNode } from 'react';

interface ScreenLayoutProps {
  /** `data-screen-label`, matching the Claude Design prototype's screens. */
  label: string;
  header: ReactNode;
  /** Optional banner under the header (offline roll, filters). */
  banner?: ReactNode;
  /** Fixed bottom content: a key-hint line, a review bar or the edit deck. */
  footer?: ReactNode;
  children: ReactNode;
}

/** Every page: a fixed header, a flexible body and a fixed footer, filling the window. */
export function ScreenLayout({ label, header, banner, footer, children }: ScreenLayoutProps) {
  return (
    <div data-screen-label={label} className="absolute inset-0 flex flex-col">
      {header}
      {banner}
      {children}
      {footer}
    </div>
  );
}
