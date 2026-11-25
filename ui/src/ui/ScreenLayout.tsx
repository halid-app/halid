import type { ReactNode } from 'react';

interface ScreenLayoutProps {
  /** Matches the design prototype's screens. */
  label: string;
  header: ReactNode;
  banner?: ReactNode;
  footer?: ReactNode;
  children: ReactNode;
}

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
