import type { LabControl } from '../../backend/contract.gen';

/**
 * What a Lab button does to the picture, as a 7px dot (the handoff's
 * `ColourHint`): C, M and Y their colour and its opposite; D darker (a
 * black dot ringed in grey) or lighter (white); K and S more (half black
 * and white, a colour wheel) or less (grey). Only in the sidebar, never by
 * a photo.
 */
const HINTS = {
  d: [{ bg: 'var(--color-raised)', ring: true }, { bg: 'var(--color-fg)' }],
  k: [{ bg: 'linear-gradient(90deg,#0a0a0a 50%,var(--color-on-photo) 50%)' }, { bg: '#7a7a78' }],
  s: [
    {
      bg: 'conic-gradient(var(--color-hint-red),var(--color-hint-yellow),var(--color-hint-green),var(--color-hint-cyan),var(--color-hint-magenta),var(--color-hint-red))',
    },
    { bg: '#7a7a78' },
  ],
  c: [{ bg: 'var(--color-hint-cyan)' }, { bg: 'var(--color-hint-red)' }],
  m: [{ bg: 'var(--color-hint-magenta)' }, { bg: 'var(--color-hint-green)' }],
  y: [{ bg: 'var(--color-hint-yellow)' }, { bg: 'var(--color-hint-blue)' }],
} as const satisfies Record<LabControl, readonly [{ bg: string; ring?: boolean }, { bg: string; ring?: boolean }]>;

interface ColourHintProps {
  k: LabControl;
  /** The more-of end (darker, more contrast, more cyan …), or the other. */
  more: boolean;
  /** Hidden: an inactive step on B&W. */
  hidden?: boolean;
}

export function ColourHint({ k, more, hidden }: ColourHintProps) {
  const hint: { bg: string; ring?: boolean } = HINTS[k][more ? 0 : 1];
  return (
    <span
      data-component="ColourHint"
      aria-hidden
      className="size-[7px] flex-none rounded-full"
      style={{
        background: hidden ? 'transparent' : hint.bg,
        boxShadow: !hidden && hint.ring ? '0 0 0 1px var(--color-fg-tertiary)' : undefined,
      }}
    />
  );
}
