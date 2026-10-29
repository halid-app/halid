// Rolls, scans and variants as the library and the roll page show them
// (FR-LIB-01, FR-VER-01…03): names, numbering and the pick.
import type {
  FrameId,
  FrameState,
  Pick,
  RollEntry,
  ScanEntry,
  ScanId,
  ScanSetup,
  SetupView,
  Sort,
  VariantSummary,
} from '../backend/contract.gen';
import { showDay } from './dates';
import type { FormatSpec } from './formats';
import { flatStatus, type Flats } from './setups';

export interface ScanInfo {
  id: ScanId;
  entry: ScanEntry;
  /** "Scan 1" is the oldest. */
  name: string;
  /** "2 Sep 2026". */
  date: string;
  /** Its own copy of the setup it was made with (FR-LENS-02). */
  setup: ScanSetup | null;
  /** That setup is no longer in the library: the scan keeps its copy. */
  removed: boolean;
  /** Its flat-field: there (as far as is known), missing, or none. */
  flat: 'flat' | 'missing' | 'none';
  /** Frame IDs in order, as last seen. */
  frames: FrameId[];
  variants: VariantSummary[];
}

/** A roll's scans, newest first, numbered from the oldest. */
export function scansOf(roll: RollEntry, setups: readonly SetupView[], flats: Flats): ScanInfo[] {
  const dated = roll.scans
    .map((entry, i) => ({ entry, i, date: entry.summary?.scanDate ?? '' }))
    .sort((a, b) => (a.date && b.date ? a.date.localeCompare(b.date) : a.date ? -1 : b.date ? 1 : 0) || a.i - b.i);
  return dated
    .map(({ entry }, n): ScanInfo => {
      const setup = entry.summary?.setup ?? null;
      const status = flatStatus(setup?.flatField, flats);
      return {
        id: entry.id,
        entry,
        name: `Scan ${n + 1}`,
        date: showDay(entry.summary?.scanDate),
        setup,
        removed: !!setup && !setups.some((s) => s.id === setup.id),
        flat: status === 'NONE' ? 'none' : status === 'MISSING' ? 'missing' : 'flat',
        frames: entry.summary?.frames ?? [],
        variants: entry.summary?.variants ?? [],
      };
    })
    .reverse();
}

/** The roll that holds a scan, and the scan's entry in it. */
export function findScan(
  rolls: Readonly<Record<string, RollEntry>> | readonly RollEntry[],
  scan: ScanId | null | undefined,
): { roll: RollEntry; entry: ScanEntry } | undefined {
  for (const roll of Object.values(rolls)) {
    const entry = roll.scans.find((e) => e.id === scan);
    if (entry) return { roll, entry };
  }
  return undefined;
}

/** The scan and variant a pick names, among a roll's scans. */
export function variantOf(scans: readonly ScanInfo[], ref: Pick | null | undefined) {
  const scan = scans.find((s) => s.id === ref?.scan) ?? scans[0];
  const variant = scan?.variants.find((v) => v.id === ref?.variant) ?? scan?.variants[0];
  return { scan, variant };
}

/** Whether two picks name the same variant of the same scan. */
export const sameVariant = (a: Pick | null | undefined, b: Pick | null | undefined) =>
  !!a && !!b && a.scan === b.scan && a.variant === b.variant;

/**
 * The variant that becomes the roll's pick when `variant`, its pick, is
 * deleted: the one before it, or the second when it's the first. None when
 * it isn't the pick.
 */
export function pickAfterDelete(
  roll: RollEntry | undefined,
  scan: ScanInfo | undefined,
  variant: VariantSummary | undefined,
): VariantSummary | undefined {
  if (!scan || !variant || !sameVariant(roll?.pick, { scan: scan.id, variant: variant.id })) return undefined;
  const at = scan.variants.indexOf(variant);
  return scan.variants[at === 0 ? 1 : at - 1];
}

/**
 * Where the pick goes when `scan`, which holds it, is removed, as the core
 * moves it: to the first variant of the roll's first other scan that has
 * one. None when it doesn't hold the pick.
 */
export function pickAfterRemoveScan(
  roll: RollEntry | undefined,
  scans: readonly ScanInfo[],
  scan: ScanInfo | undefined,
): { scan: ScanInfo; variant: VariantSummary } | undefined {
  if (!roll || !scan || roll.pick?.scan !== scan.id) return undefined;
  const next = roll.scans.find((e) => e.id !== scan.id && e.summary?.variants.length);
  const other = scans.find((sc) => sc.id === next?.id);
  return other?.variants[0] && { scan: other, variant: other.variants[0] };
}

export interface FrameSummary {
  id: FrameId;
  /** Frame number, from 1. */
  index: number;
  state: FrameState;
  /** Its rendered look, which names its thumbnail. */
  look: string;
}

/** A variant's frames as the library shows them: from the scan's summary. */
export const summaryFrames = (scan: ScanInfo | undefined, variant: VariantSummary | undefined): FrameSummary[] =>
  scan && variant
    ? scan.frames.map((id, i) => ({
        id,
        index: i + 1,
        state: variant.states[i] ?? 'auto',
        look: variant.looks[i] ?? '',
      }))
    : [];

/** A roll is offline when one of its scans is (FR-LIB-11). */
export const isOffline = (roll: RollEntry, offline: Record<ScanId, true>) => roll.scans.some((s) => offline[s.id]);

/** Rolls in `list` shot on the same day as `r`, in seq order. */
const sameDayRolls = (list: readonly RollEntry[], r: RollEntry) =>
  r.shot.start ? list.filter((x) => x.shot.start === r.shot.start).sort((a, b) => (a.seq ?? 0) - (b.seq ?? 0)) : [r];

export interface RowInfo {
  /** Sorting by shot date and another roll shares this day. */
  grouped: boolean;
  /** First roll of its day group: print the day heading above it. */
  dayHeading: string | null;
  meta: string;
  /** "1/2" among rolls shot the same day; empty otherwise. */
  seqText: string;
}

/** A roll as the library shows it, a row of the strips or a sleeve page: its pick, the pick's frames, and its words. */
export interface LibraryRoll {
  roll: RollEntry;
  scan: ScanInfo | undefined;
  variant: VariantSummary | undefined;
  format: FormatSpec;
  frames: FrameSummary[];
  offline: boolean;
  info: RowInfo;
}

/** Header text for a library row or sleeve label (handoff: Library strips view). */
export function libraryRowInfo(
  list: readonly RollEntry[],
  r: RollEntry,
  i: number,
  sort: Sort,
  formatLabel: string,
  shot: string,
): RowInfo {
  const day = sameDayRolls(list, r);
  const grouped = sort === 'shot' && day.length > 1;
  // Name the camera only when rolls on the same day came from different cameras.
  const showCamera = day.length > 1 && new Set(day.map((x) => x.camera)).size > 1;
  const meta = [
    r.stock?.name,
    formatLabel,
    grouped ? null : shot,
    showCamera ? r.camera : null,
    `${r.scans.length} scan${r.scans.length > 1 ? 's' : ''}`,
  ]
    .filter(Boolean)
    .join(' · ');
  const first = grouped && (i === 0 || list[i - 1].shot.start !== r.shot.start);
  return {
    grouped,
    dayHeading: first ? `${showDay(r.shot.start).toUpperCase()} · ${day.length} ROLLS` : null,
    meta,
    seqText: day.length > 1 ? `${day.indexOf(r) + 1}/${day.length}` : '',
  };
}

/** The drive a path is on, for "Found ARCHIVE-02". */
export const driveOf = (path: string) => /^\/Volumes\/([^/]+)/.exec(path)?.[1] ?? path;
