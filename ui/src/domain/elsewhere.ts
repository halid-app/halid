// What a change saved on another computer says (FR-DATA-09); the decisions are the core's.
import type { RollEntry, ScanId } from '../backend/contract.gen';
import { findScan, scanNameIn } from './rolls';

/** "Tri-X · Jun 2026 · Scan 1"; empty for a scan the library no longer has. */
export function scanOf(rolls: Readonly<Record<string, RollEntry>> | readonly RollEntry[], scan: ScanId): string {
  const roll = findScan(rolls, scan)?.roll;
  return roll ? `${roll.name} · ${scanNameIn(roll, scan)}` : '';
}

export const reloadedText = (name: string) =>
  `${name || 'This scan'} was saved on another computer: you’re seeing that version now`;
