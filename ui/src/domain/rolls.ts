import { countAccepted } from './frames';
import type { SortKey } from './library';
import type { Frame, Roll, VariantRef } from './types';

export const variantAt = (r: Roll, ref: VariantRef) => {
  const scan = r.scans[ref.s] ?? r.scans[0];
  const variant = scan.variants[ref.v] ?? scan.variants[0];
  return { scan, variant };
};

/** The frames of the roll's pick: what the library and roll page show. */
export const pickFrames = (r: Roll): Frame[] => variantAt(r, r.pick).variant.frames;

export const acceptedCount = (r: Roll) => countAccepted(pickFrames(r));

export function isDone(r: Roll) {
  const frames = pickFrames(r);
  const skipped = frames.filter((f) => f.state === 'SKIPPED').length;
  return countAccepted(frames) >= frames.length - skipped;
}

/** Rolls in `list` shot on the same day as `r`, in seq order. */
export const sameDayRolls = (list: Roll[], r: Roll) =>
  r.from ? list.filter((x) => x.from === r.from).sort((a, b) => (a.seq ?? 0) - (b.seq ?? 0)) : [r];

export interface RowInfo {
  /** Sorting by shot date and another roll shares this day. */
  grouped: boolean;
  /** First roll of its day group: print the day heading above it. */
  dayHeading: string | null;
  meta: string;
  /** "1/2" among rolls shot the same day; empty otherwise. */
  seqText: string;
}

/** Header text for a library row or sleeve label (handoff: Library strips view). */
export function libraryRowInfo(
  list: Roll[],
  r: Roll,
  i: number,
  sort: SortKey,
  formatLabel: string,
  shot: string,
): RowInfo {
  const day = sameDayRolls(list, r);
  const grouped = sort === 'shot' && day.length > 1;
  // Name the camera only when rolls on the same day came from different cameras.
  const showCamera = day.length > 1 && new Set(day.map((x) => x.camera)).size > 1;
  const meta = [
    r.stock,
    formatLabel,
    grouped ? null : shot,
    showCamera ? r.camera : null,
    `${r.scans.length} scan${r.scans.length > 1 ? 's' : ''}`,
  ]
    .filter(Boolean)
    .join(' · ');
  const first = grouped && (i === 0 || list[i - 1].from !== r.from);
  return {
    grouped,
    dayHeading: first ? `${r.from.toUpperCase()} · ${day.length} ROLLS` : null,
    meta,
    seqText: day.length > 1 ? `${day.indexOf(r) + 1}/${day.length}` : '',
  };
}
