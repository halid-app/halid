// Rolls, scans and variants as the library and the roll page show them (FR-LIB-01, FR-VER-01…03).
import type {
  FrameId,
  FrameState,
  GonePlace,
  LibraryView,
  Pick,
  RollEntry,
  RollId,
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

/** "Scan 1" is the oldest: the core keeps a roll's scans in that order, so the export names them the same. */
const scanName = (n: number) => `Scan ${n + 1}`;

export const scanNameIn = (roll: RollEntry, scan: ScanId) => scanName(roll.scans.findIndex((e) => e.id === scan));

/** A roll's scans, newest first. */
export function scansOf(roll: RollEntry, setups: readonly SetupView[], flats: Flats): ScanInfo[] {
  return roll.scans
    .map((entry, n): ScanInfo => {
      const setup = entry.summary?.setup ?? null;
      const status = flatStatus(setup?.flatField, flats);
      return {
        id: entry.id,
        entry,
        name: scanName(n),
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

/** A scan on its roll page: its roll's pick, if it's this scan's, or its first variant. */
export function rowOf(rolls: Readonly<Record<string, RollEntry>>, roll: RollId, scan: ScanId): Pick {
  const pick = rolls[roll]?.pick;
  if (pick?.scan === scan) return pick;
  return { scan, variant: findScan(rolls, scan)?.entry.summary?.variants[0]?.id ?? 'default' };
}

/** The scan and variant a pick names, among a roll's scans. */
export function variantOf(scans: readonly ScanInfo[], ref: Pick | null | undefined) {
  const scan = scans.find((s) => s.id === ref?.scan) ?? scans[0];
  const variant = scan?.variants.find((v) => v.id === ref?.variant) ?? scan?.variants[0];
  return { scan, variant };
}

export const sameVariant = (a: Pick | null | undefined, b: Pick | null | undefined) =>
  !!a && !!b && a.scan === b.scan && a.variant === b.variant;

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

/** As the core finds (FR-LIB-11). */
export const isOffline = (view: LibraryView | null | undefined, roll: RollId) => !!view?.offline.includes(roll);

/** What an offline roll's row says: only what's known, a folder not found, not why (FR-LIB-11). */
export function offlineText(scans: readonly ScanInfo[], pick: ScanInfo | undefined, offline: Record<ScanId, true>) {
  if (pick && offline[pick.id]) return 'folder not found · cached thumbnails';
  const missing = scans.find((s) => offline[s.id]);
  return missing ? `${missing.name}’s folder not found` : 'folder not found';
}

/** The place an offline roll went with others, which the library says once (FR-LIB-11). */
export const gonePlace = (view: LibraryView | null | undefined, roll: RollId) =>
  view?.gone.find((p) => p.rolls.includes(roll));

/** Its row's words: the drive, or the folder. */
export const placeText = (p: GonePlace) =>
  p.drive ? `on ${p.drive}` : `in ${p.path.split(/[\\/]/).findLast(Boolean) ?? p.path}`;

/** Rolls in `list` shot on the same day as `r`, in seq order. */
const sameDayRolls = (list: readonly RollEntry[], r: RollEntry) =>
  r.shot.start ? list.filter((x) => x.shot.start === r.shot.start).sort((a, b) => (a.seq ?? 0) - (b.seq ?? 0)) : [r];

export interface RowInfo {
  /** Sorting by shot date, shot the same day as the roll above it. */
  tight: boolean;
  meta: string;
  /** "1 of 2" among rolls shot the same day; empty otherwise. */
  seqText: string;
}

/** A roll as the library shows it, a row of the strips or a sleeve page: its pick, the pick's frames, and its words. */
export interface LibraryRoll {
  roll: RollEntry;
  scan: ScanInfo | undefined;
  variant: VariantSummary | undefined;
  format: FormatSpec;
  frames: FrameSummary[];
  /** What it says while offline, and whether it has a Locate… of its own: one gone with others has the library's. */
  offline: { text: string; locate: boolean } | null;
  info: RowInfo;
}

export interface RowText {
  sort: Sort;
  formatLabel: string;
  shot: string;
  /** Its name says its stock already, as the core finds (FR-LIB-01). */
  stockNamed: boolean;
  /** Another roll that day came from another camera, as the core finds (FR-LIB-01). */
  cameraShown: boolean;
}

/** Header text for a library row or sleeve label. */
export function libraryRowInfo(
  list: readonly RollEntry[],
  r: RollEntry,
  i: number,
  { sort, formatLabel, shot, stockNamed, cameraShown }: RowText,
): RowInfo {
  const day = sameDayRolls(list, r);
  const meta = [
    stockNamed ? null : r.stock?.name,
    formatLabel,
    shot,
    cameraShown ? r.camera : null,
    `${r.scans.length} scan${r.scans.length > 1 ? 's' : ''}`,
  ]
    .filter(Boolean)
    .join(' · ');
  return {
    tight: sort === 'shot' && i > 0 && !!r.shot.start && list[i - 1].shot.start === r.shot.start,
    meta,
    seqText: day.length > 1 ? `${day.indexOf(r) + 1} of ${day.length}` : '',
  };
}

/** The drive a path is on, for "Found ARCHIVE-02". */
export const driveOf = (path: string) => /^\/Volumes\/([^/]+)/.exec(path)?.[1] ?? path;
