// UI-side data model (SPEC §6.11, §6.12, §9.6). A roll is the physical film,
// a scan one folder of RAW files, a variant one set of corrections on a scan.

export type FrameState = 'AUTO' | 'CORRECTED' | 'ACCEPTED' | 'SKIPPED';

export type StepKey = 'd' | 'c' | 'm' | 'y' | 'k';
export type Steps = Record<StepKey, number>;

export interface Frame {
  /** Frame number in file order, 1-based. */
  n: number;
  /** Lab steps from the auto result (SPEC §5.2). */
  steps: Steps;
  state: FrameState;
  /**
   * Stand-ins for the real pipeline, used only by src/mock/preview.ts: how
   * far this frame's auto result is off (drives the faked look) and a seed
   * for its faked histogram. The Rust side will supply images and
   * histograms instead.
   */
  mock: { cast: Steps; seed: number };
}

export interface Variant {
  name: string;
  frames: Frame[];
}

export interface Scan {
  name: string;
  /** Display date, e.g. "2 Sep 2026". */
  date: string;
  /** ISO date for sorting. */
  dateSort: string;
  setup: string;
  flat: boolean;
  variants: Variant[];
}

export interface VariantRef {
  s: number;
  v: number;
}

export type Process = 'C-41' | 'B&W' | 'E-6';
export type FormatKey = '35mm' | 'half' | '6x45' | '6x6' | '6x7' | '6x9';

export interface Roll {
  id: string;
  name: string;
  /** Order among rolls shot on the same day. */
  seq?: number;
  stock: string;
  process: Process;
  iso: number;
  format: FormatKey;
  bw: boolean;
  /** Shot dates as typed, e.g. "12 Aug 2026". Both optional. */
  from: string;
  to: string;
  /** Shot on a single day: the end date is hidden. */
  single?: boolean;
  /** ISO date of `from`, for sorting. */
  shotSort: string;
  camera: string;
  lens: string;
  notes: string;
  offline: boolean;
  path: string;
  levels: 'Roll' | 'Frame';
  pick: VariantRef;
  scans: Scan[];
}

export type Screen = 'library' | 'roll' | 'import' | 'scan' | 'detail';
export type Surround = 'black' | 'dark' | 'mid';
export type ReviewMode = 'grid' | 'strip' | 'single';
export type LibView = 'strips' | 'sleeve';
export type SortKey = 'shot' | 'scan' | 'stock' | 'name';

export interface Filters {
  process?: 'C-41' | 'B&W';
  format?: '35mm' | '120';
  status?: 'progress' | 'done' | 'offline';
  camera?: string;
  year?: string;
}

export const DETAIL_TABS = ['Lab', 'Film', 'Base', 'Levels', 'Tone', 'Color', 'Lens', 'Crop', 'Export'] as const;
export type DetailTab = (typeof DETAIL_TABS)[number];
