// What "Locate…" says (FR-LIB-11): the scan it expected, what the chosen
// folder holds, and the outcome. The decisions are the core's.
import type { RollEntry, ScanBrief, ScanId, SetupView } from '../backend/contract.gen';
import { showDay } from './dates';
import { scansOf, type ScanInfo } from './rolls';
import type { Flats } from './setups';

/** A scan of the library, with its roll: "Tri-X · Jun 2026 · Scan 1". */
export function scanName(
  rolls: readonly RollEntry[],
  scan: ScanId,
  setups: readonly SetupView[],
  flats: Flats,
): string {
  const roll = rolls.find((r) => r.scans.some((s) => s.id === scan));
  const info: ScanInfo | undefined = roll && scansOf(roll, setups, flats).find((s) => s.id === scan);
  return roll && info ? `${roll.name} · ${info.name}` : '';
}

/** "Tri-X · Jun 2026 · Scan 1 — 36 RAW files, captured 10 Jun 2026"; a folder without saved state, its files. */
export function briefText(brief: ScanBrief, named: (scan: ScanId) => string): string {
  const files = `${brief.files} RAW file${brief.files === 1 ? '' : 's'}`;
  const captured = brief.scanned ? `, captured ${showDay(brief.scanned)}` : '';
  const who = (brief.scan && named(brief.scan)) || brief.roll || 'No saved state';
  return `${who} — ${files}${captured}`;
}

/** The toast when a scan is back, and the others found with it aren't. */
export const backOnlineText = (roll: string, path: string) => `${roll} is back online · ${path}`;

/** The toast when its state was written into a folder of its RAW files. */
export const stateWrittenText = (roll: string, files: number) =>
  `${roll} relinked — no saved state in the folder, but its ${files} RAW files match this scan`;

export const foundText = (n: number) =>
  `${n} other offline scan${n === 1 ? ' was' : 's were'} found at the same new place and relinked too:`;
