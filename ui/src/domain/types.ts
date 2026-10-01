// UI-only types. The data model (rolls, scans, variants, frames) is the
// backend's, generated into src/backend/contract.gen.ts.

export type Screen = 'library' | 'roll' | 'import' | 'scan' | 'detail';
export type Surround = 'black' | 'dark' | 'mid';
export type ReviewMode = 'grid' | 'strip' | 'single';
export type LibView = 'strips' | 'sleeve';
export const DETAIL_TABS = ['Lab', 'Film', 'Base', 'Levels', 'Tone', 'Color', 'Lens', 'Crop', 'Export'] as const;
export type DetailTab = (typeof DETAIL_TABS)[number];
