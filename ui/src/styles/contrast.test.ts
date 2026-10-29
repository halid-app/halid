// @vitest-environment node
// The contrast of text, lines and the focus ring in both themes (NFR-ACC-01),
// read from the tokens: the standard theme is the handoff's palette; high
// contrast replaces some of its colours (high-contrast.json).
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import high from './high-contrast.json';

const read = (file: string) => readFileSync(new URL(file, import.meta.url), 'utf8');
// The themes' blocks: tokens.css's @theme and index.css's, before the high-contrast rule.
const themed = (read('./tokens.css').split(':root[data-contrast')[0] ?? '') + read('./index.css');

const STANDARD: Record<string, string> = Object.fromEntries(
  [...themed.matchAll(/--color-([a-z0-9-]+): ([^;]+);/g)].map((m) => [m[1], m[2].trim()]),
);
const HIGH: Record<string, string> = {
  ...STANDARD,
  ...Object.fromEntries(
    Object.entries(high)
      .filter(([k]) => !k.startsWith('$'))
      .map(([k, v]) => [k.replace(/^color-/, ''), v]),
  ),
};

const linear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const clamp = (v: number) => Math.min(1, Math.max(0, v));

/** A colour's linear sRGB: #rrggbb, or oklch(L C H). */
function rgb(value: string): [number, number, number] {
  const hex = /^#([0-9a-f]{6})$/i.exec(value)?.[1];
  if (hex) return [0, 2, 4].map((i) => linear(parseInt(hex.slice(i, i + 2), 16) / 255)) as [number, number, number];
  const ok = /^oklch\(([\d.]+) ([\d.]+) ([\d.]+)\)$/.exec(value);
  if (!ok) throw new Error(`not a colour this test reads: ${value}`);
  const [L, C, H] = ok.slice(1).map(Number);
  const a = C * Math.cos((H * Math.PI) / 180);
  const b = C * Math.sin((H * Math.PI) / 180);
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    clamp(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
    clamp(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
    clamp(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s),
  ];
}

const luminance = (value: string) => {
  const [r, g, b] = rgb(value);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

/** WCAG's contrast ratio of two colours. */
export const ratio = (a: string, b: string) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

/** What text and lines stand on: the page, panels, fields, rows, toasts and tooltips. */
const GROUNDS = [
  'app',
  'panel',
  'raised',
  'field',
  'hover',
  'toast',
  'tooltip-bg',
  'frame-panel',
  'row-hover',
  'row-selected',
  'press',
  'job-selected',
  'well',
];

/** Every pair of `fgs` on `grounds` below `min`, as readable lines. */
function below(theme: Record<string, string>, fgs: string[], grounds: string[], min: number): string[] {
  return fgs.flatMap((fg) =>
    grounds
      .filter((g) => ratio(theme[fg], theme[g]) < min)
      .map((g) => `${fg} on ${g}: ${ratio(theme[fg], theme[g]).toFixed(2)}`),
  );
}

/** Text a reader needs: names, values, labels, readouts, states. */
const TEXT = [
  'fg',
  'fg-secondary',
  'fg-tertiary',
  'fg-soft',
  'cap',
  'step-zero',
  'scope-tag',
  'state-auto-fg',
  'state-corrected-fg',
];

describe('contrast (NFR-ACC-01)', () => {
  it('high contrast replaces only colours there are', () => {
    const unknown = Object.keys(high).filter((k) => !k.startsWith('$') && !(k.replace(/^color-/, '') in STANDARD));
    expect(unknown).toEqual([]);
  });

  it('the standard theme: its text is AA (4.5:1), labels and hints 3:1', () => {
    expect(below(STANDARD, TEXT, GROUNDS, 4.5)).toEqual([]);
    // The handoff's quiet text: small caps labels, a skipped frame's state.
    expect(below(STANDARD, ['fg-muted', 'state-skipped-fg'], ['app', 'panel', 'raised', 'field'], 3)).toEqual([]);
  });

  it('high contrast: all its text is AAA (7:1), and 4.5:1 on a selected option', () => {
    const all = [...TEXT, 'fg-muted', 'fg-faint', 'state-skipped-fg'];
    expect(below(HIGH, all, GROUNDS, 7)).toEqual([]);
    expect(below(HIGH, all, ['selected'], 4.5)).toEqual([]);
    // The film's edge print, where it's printed: on the film and the page.
    expect(below(HIGH, ['edge'], ['film-base', 'app', 'panel', 'raised'], 7)).toEqual([]);
    // The date picker's days of the months around: quieter than the month's, AA.
    expect(below(HIGH, ['out-of-month'], GROUNDS, 4.5)).toEqual([]);
    // What says "not now" stays apart from the ground: 3:1.
    expect(below(HIGH, ['fg-disabled', 'inactive', 'cap-inactive'], ['app', 'panel', 'raised'], 3)).toEqual([]);
  });

  it('high contrast: lines and badges that mark a control are 3:1', () => {
    const lines = [
      'line',
      'line-strong',
      'line-emphasis',
      'line-popover',
      'line-badge',
      'tooltip-border',
      'scope-tag-border',
      'state-auto-border',
      'state-skipped-border',
      'state-corrected-border',
    ];
    expect(below(HIGH, lines, ['app', 'panel', 'raised', 'field'], 3)).toEqual([]);
  });

  it('the focus ring is 3:1 on every ground, and a primary button’s text 4.5:1, in both themes', () => {
    for (const theme of [STANDARD, HIGH]) {
      expect(below(theme, ['accent'], [...GROUNDS, 'selected'], 3)).toEqual([]);
      expect(ratio(theme['accent-ink'], theme.accent)).toBeGreaterThanOrEqual(4.5);
    }
  });
});
