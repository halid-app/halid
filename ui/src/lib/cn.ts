import { clsx, type ClassValue } from 'clsx';
import { extendTailwindMerge } from 'tailwind-merge';
import tokens from '../styles/design-tokens.json';

// Teach tailwind-merge the design-token scales (src/styles/tokens.css), so
// e.g. `text-label` (a size) and `text-fg` (a colour) are not treated as the
// same utility and silently dropped. The names are the generator's
// (scripts/gen-tokens.mjs), from the same tokens.
const kebab = (s: string) => s.replace(/([a-z0-9])([A-Z])/g, '$1-$2').toLowerCase();
/** The sizes, a group's members named after it: `sidebar-min`. */
const sizes = Object.entries(tokens.size).flatMap(([k, v]) =>
  typeof v === 'object' ? Object.keys(v).map((k2) => `${kebab(k)}-${kebab(k2)}`) : [kebab(k)],
);

const twMerge = extendTailwindMerge({
  extend: {
    theme: {
      text: Object.keys(tokens.type).map(kebab),
      radius: Object.keys(tokens.radius).map(kebab),
      shadow: Object.keys(tokens.shadow).map(kebab),
      spacing: sizes,
    },
  },
});

export const cn = (...inputs: ClassValue[]) => twMerge(clsx(inputs));
