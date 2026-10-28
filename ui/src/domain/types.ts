// UI-only types. The data model (rolls, scans, variants, frames) is the
// backend's, generated into src/backend/contract.gen.ts.

export type Screen = 'library' | 'roll' | 'import' | 'scan' | 'detail';

/**
 * The surrounds Review and Edit show photos on, directly (FR-VIEW-06; hard
 * rule 7), in the order `B` cycles them: each one's name and colour.
 */
export const SURROUNDS = {
  black: { label: 'Black', bg: 'var(--color-surround-black)' },
  dark: { label: 'Dark', bg: 'var(--color-surround-dark)' },
  mid: { label: 'Mid', bg: 'var(--color-surround-mid)' },
} as const;
export type Surround = keyof typeof SURROUNDS;
export const SURROUND_KEYS = Object.keys(SURROUNDS) as Surround[];

/** Review's layouts, in the order `V` cycles them: each one's name. */
export const REVIEW_MODES = { grid: 'Overview', strip: 'Strip', single: 'Single' } as const;
export type ReviewMode = keyof typeof REVIEW_MODES;
export const REVIEW_MODE_KEYS = Object.keys(REVIEW_MODES) as ReviewMode[];

export type LibView = 'strips' | 'sleeve';
/** Edit's sidebar tabs, on keys 1–5 (SPEC §10.2). */
export const DETAIL_TABS = ['Lab', 'Base', 'Levels', 'Frame', 'Export'] as const;
export type DetailTab = (typeof DETAIL_TABS)[number];
