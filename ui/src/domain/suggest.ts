// What a roll's film camera and lens fields offer as you type (FR-LIB-06):
// the ones on earlier rolls in the library, most recent first, never made
// up. A lens comes first when it was used with the camera typed.
import type { RollEntry } from '../backend/contract.gen';

/** How many a field offers at once. */
const SHOWN = 6;

const key = (s: string) => s.trim().toLowerCase();

/** The rolls, the latest shot first; those without dates last, as the library has them. */
const latestFirst = (rolls: readonly RollEntry[]) =>
  [...rolls].sort((a, b) => (b.shot.start ?? '').localeCompare(a.shot.start ?? ''));

/** Each value once, as it was first written, in the rolls' order. */
function distinct(values: string[]): string[] {
  const seen = new Set<string>();
  return values.filter((v) => {
    const k = key(v);
    if (!k || seen.has(k)) return false;
    seen.add(k);
    return true;
  });
}

/** The cameras on the library's rolls, most recent first. */
export const cameras = (rolls: readonly RollEntry[]) => distinct(latestFirst(rolls).map((r) => r.camera));

/** The lenses on the library's rolls: those used with `camera` first, then the rest, each most recent first. */
export function lenses(rolls: readonly RollEntry[], camera: string): string[] {
  const all = latestFirst(rolls);
  const withIt = key(camera) ? all.filter((r) => key(r.camera) === key(camera)) : [];
  return distinct([...withIt, ...all].map((r) => r.lens));
}

/** From this many letters typed, a name one letter off is offered too: "Leice" finds "Leica M4-P". */
const NEAR_FROM = 4;

/** Whether `a` and `b` are at most one letter apart: one changed, added or left out. */
function oneOff(a: string, b: string): boolean {
  if (Math.abs(a.length - b.length) > 1) return false;
  let i = 0;
  while (i < a.length && i < b.length && a[i] === b[i]) i++;
  // After the first difference the rest is the same, past the letter changed, added or left out.
  return a.slice(i + (a.length >= b.length ? 1 : 0)) === b.slice(i + (b.length >= a.length ? 1 : 0));
}

/**
 * What a field offers for what's typed: each that contains it, then each one
 * letter off it so far, the typed value itself aside.
 */
export function offered(options: readonly string[], typed: string): string[] {
  const k = key(typed);
  const others = options.filter((o) => key(o) !== k);
  const containing = others.filter((o) => key(o).includes(k));
  const near =
    k.length < NEAR_FROM
      ? []
      : others.filter(
          (o) => !containing.includes(o) && [-1, 0, 1].some((d) => oneOff(key(o).slice(0, k.length + d), k)),
        );
  return [...containing, ...near].slice(0, SHOWN);
}
