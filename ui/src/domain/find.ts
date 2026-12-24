// What the search for scans under a folder says (FR-LIB-15); the decisions are the core's.
import type { FindStage, FindView, FoundVerdict } from '../backend/contract.gen';

const n = (count: number, one: string, many = `${one}s`) => `${count} ${count === 1 ? one : many}`;

/** Add has something to do: scans to add or relink. */
export const addable = (find: FindView | null) =>
  find?.stage.type === 'found' && find.stage.adds + find.stage.relinks > 0;

export const lookingText = ({ looked, found }: Extract<FindStage, { type: 'looking' }>) =>
  `Looked in ${n(looked, 'folder')} · ${n(found, 'scan')} found`;

/** "Add 3 scans", "Relink 1 scan", "Add 3 scans and relink 1". */
export function addLabel({ adds, relinks }: Extract<FindStage, { type: 'found' }>): string {
  if (!relinks) return `Add ${n(adds, 'scan')}`;
  if (!adds) return `Relink ${n(relinks, 'scan')}`;
  return `Add ${n(adds, 'scan')} and relink ${relinks}`;
}

/** What Add did, and what it left: folders that changed after the search found them. */
export function addedText({ added, relinked, rolls, left }: Extract<FindStage, { type: 'added' }>): string {
  const done = [
    added ? `Added ${n(added, 'scan')}${rolls ? `, in ${n(rolls, 'new roll')}` : ''}` : '',
    relinked ? `${added ? 'relinked' : 'Relinked'} ${n(relinked, 'offline scan')}` : '',
  ].filter(Boolean);
  const said = done.length ? `${done.join(', and ')}.` : 'Nothing was added.';
  const changed = left
    ? ` ${n(left, 'folder')} changed after the search found ${left === 1 ? 'it' : 'them'}, and ${left === 1 ? 'was' : 'were'} left as ${left === 1 ? 'it was' : 'they were'}.`
    : '';
  return said + changed;
}

/** A found scan's badge, what it means, and whether Add acts on it. */
interface Verdict<V> {
  badge: string;
  text: (v: V) => string;
  acts: boolean;
}

const VERDICTS: { [T in FoundVerdict['type']]: Verdict<Extract<FoundVerdict, { type: T }>> } = {
  add: { badge: 'ADD', text: () => '', acts: true },
  relink: { badge: 'RELINK', text: (v) => `Offline in the library, last seen at ${v.from}`, acts: true },
  inLibrary: { badge: 'IN LIBRARY', text: () => '', acts: false },
  elsewhereInLibrary: { badge: 'COPY', text: (v) => `The library has this scan at ${v.at}`, acts: false },
  copy: { badge: 'COPY', text: (v) => `The same scan as ${v.of}`, acts: false },
};

export function verdictOf(v: FoundVerdict): { badge: string; text: string; acts: boolean } {
  const spec = VERDICTS[v.type] as Verdict<FoundVerdict>;
  return { badge: spec.badge, text: spec.text(v), acts: spec.acts };
}

/** A found folder's place under the one searched: "2026/03 portra". */
export function underRoot(root: string, path: string): string {
  const rest = path.startsWith(root) ? path.slice(root.length).replace(/^[/\\]+/, '') : path;
  return rest || path;
}
