// @vitest-environment node
// Keeps the code in sync with the Claude Design tokens (design-tokens.json).
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { fmt, type NamedFormat } from '../domain/formats';
import tokens from './design-tokens.json';

const css =
  readFileSync(new URL('./tokens.css', import.meta.url), 'utf8') +
  readFileSync(new URL('./index.css', import.meta.url), 'utf8');
const names = (ns: string) => new Set([...css.matchAll(new RegExp(`--${ns}-([a-z0-9-]+):`, 'g'))].map((m) => m[1]));

describe('design tokens', () => {
  it('tokens.css and DESIGN.md are generated from the tokens', () => {
    expect(() => execFileSync('node', ['scripts/gen-tokens.mjs', '--check'], { stdio: 'pipe' })).not.toThrow();
  });

  it('no utility name is both a colour and a type size', () => {
    // `text-X` would be ambiguous: Tailwind picks one meaning, tailwind-merge
    // the other, and a class silently disappears (this happened with `keycap`).
    const colours = names('color');
    const sizes = [...names('text')].filter((n) => !n.includes('--'));
    expect(sizes.filter((n) => colours.has(n))).toEqual([]);
  });

  it("the backend's film formats match the handoff", () => {
    const key = {
      '35mm': '35mm',
      'half-frame': 'half',
      '6x4.5': '645',
      '6x6': '6x6',
      '6x7': '6x7',
      '6x9': '6x9',
    } as const satisfies Record<NamedFormat, keyof typeof tokens.film.formats>;
    for (const [format, k] of Object.entries(key) as [NamedFormat, keyof typeof tokens.film.formats][]) {
      const spec = fmt(format);
      const t = tokens.film.formats[k];
      // The handoff rounds aspects to two places; the backend has the frame's real size.
      expect({ per: spec.per, ar: Math.round(spec.ar * 100) / 100, sp: spec.sp }).toEqual({
        per: t.perStrip,
        ar: t.aspect,
        sp: t.perforations,
      });
    }
  });
});
