// What a roll's film camera and lens fields offer as you type (FR-LIB-06):
// the ones on earlier rolls in the library, most recent first, never made
// up. A lens comes first when it was used with the camera typed.
import type { RollEntry } from '../backend/contract.gen';

/** How many a field offers at once. */
export const SHOWN = 6;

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

/** What a field offers for what's typed: each that contains it, the typed value itself aside. */
export function offered(options: readonly string[], typed: string): string[] {
  const k = key(typed);
  return options.filter((o) => key(o) !== k && key(o).includes(k)).slice(0, SHOWN);
}
