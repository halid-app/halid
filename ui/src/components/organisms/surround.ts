import type { Surround } from '../../domain/types';

/** Edit and Review show photos directly on the surround colour (hard rule 7). */
export const SURROUND_BG: Record<Surround, string> = {
  black: 'var(--color-surround-black)',
  dark: 'var(--color-surround-dark)',
  mid: 'var(--color-surround-mid)',
};
