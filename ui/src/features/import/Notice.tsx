import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';

/** How much it weighs, by shape and weight alone: colour is the photos' (SPEC §10). */
const TONES = {
  /** Said in passing: "SAME DAY". */
  info: { box: 'border-line', label: 'text-fg-secondary' },
  /** Worth acting on, but the import goes on: "EXPOSURE". */
  warn: { box: 'border-line-strong', label: 'text-fg' },
  /** Continue is off until it's dealt with: "CAN’T IMPORT". */
  blocking: { box: 'border-line-emphasis', label: 'rounded-badge bg-fg px-1.5 text-app' },
} as const;

export type NoticeTone = keyof typeof TONES;

export function Notice({
  label,
  tone,
  children,
  actions,
}: {
  label: string;
  tone: NoticeTone;
  children: ReactNode;
  /** The ways out it offers, beside what it says. */
  actions?: ReactNode;
}) {
  const t = TONES[tone];
  return (
    <div
      data-component="Notice"
      data-tone={tone}
      className={cn('flex gap-3 rounded-control border bg-panel px-3.5 py-3', t.box)}
    >
      <span
        className={cn('flex-none self-start font-mono text-badge leading-4.5 font-semibold tracking-[.08em]', t.label)}
      >
        {label}
      </span>
      <div className="flex min-w-0 flex-1 flex-col gap-2.5">
        <span className="text-control leading-normal text-pretty text-fg-secondary">{children}</span>
        {actions && <div className="flex flex-wrap gap-2">{actions}</div>}
      </div>
    </div>
  );
}
