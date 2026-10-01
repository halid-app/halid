import { clsx, type ClassValue } from 'clsx';
import { extendTailwindMerge } from 'tailwind-merge';

// Teach tailwind-merge the design-token scales (src/styles/tokens.css), so
// e.g. `text-label` (a size) and `text-fg` (a colour) are not treated as the
// same utility and silently dropped.
const twMerge = extendTailwindMerge({
  extend: {
    theme: {
      text: ['readout-xl', 'readout-l', 'title', 'heading', 'body', 'small', 'label', 'badge', 'edge-print', 'keycap'],
      radius: ['badge', 'control', 'dialog'],
      spacing: ['header', 'top-bar', 'control', 'control-l', 'keycap', 'deck-a', 'deck-b', 'hint-line'],
    },
  },
});

export const cn = (...inputs: ClassValue[]) => twMerge(clsx(inputs));
