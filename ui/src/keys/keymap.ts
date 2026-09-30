// Key maps are data (SPEC §7, §9.3): bindings match `KeyboardEvent.code`, the
// physical key, so the correction block sits in the same place on QWERTY,
// AZERTY and QWERTZ. Remapping (FR-KEY-06) swaps these tables.
import type { StepKey } from '../domain/types';

/** Letters preset: + on the top row, − on the home row (SPEC §7.2). */
export const CORRECTION_KEYS: Record<string, [StepKey, 1 | -1]> = {
  KeyQ: ['d', 1],
  KeyA: ['d', -1],
  KeyW: ['c', 1],
  KeyS: ['c', -1],
  KeyE: ['m', 1],
  KeyD: ['m', -1],
  KeyR: ['y', 1],
  KeyF: ['y', -1],
  KeyT: ['k', 1],
  KeyG: ['k', -1],
};

/** The key caps shown under the large readout, per step. */
export const CORRECTION_CAPS: Record<StepKey, [string, string]> = {
  d: ['Q', 'A'],
  c: ['W', 'S'],
  m: ['E', 'D'],
  y: ['R', 'F'],
  k: ['T', 'G'],
};

/** Shift multiplies a correction step (SPEC §5.2). */
export const COARSE_FACTOR = 4;
