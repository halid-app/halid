// The changelog (NFR-DIST-02): CHANGELOG.md as Knope writes it, split into
// versions for Help's What's new, the first start after an update, and the
// update's notes, which show the versions after the one that runs. Each
// version's Markdown is rendered by ChangelogText.
import { REPO } from './help';

/** A version's part of the changelog. */
export interface ChangelogVersion {
  version: string;
  /** ISO date, when the heading has one. */
  date: string | null;
  lines: string[];
}

const VERSION_HEADING = /^## (\S+)(?: \((\d{4}-\d{2}-\d{2})\))?\s*$/;

/** The versions in `md`, in its order (newest first), each from its `## <version> (<date>)` heading. */
export function parseChangelog(md: string): ChangelogVersion[] {
  const out: ChangelogVersion[] = [];
  for (const line of md.split('\n')) {
    const heading = VERSION_HEADING.exec(line);
    if (heading) out.push({ version: heading[1], date: heading[2] ?? null, lines: [] });
    else out.at(-1)?.lines.push(line);
  }
  return out;
}

type Semver = { core: number[]; pre: string[] };

function semver(v: string): Semver | null {
  const m = /^v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+.*)?$/.exec(v.trim());
  return m ? { core: [+m[1], +m[2], +m[3]], pre: m[4] ? m[4].split('.') : [] } : null;
}

/** -1, 0 or 1 as semantic versions order (a pre-release before its release); null when either isn't one. */
export function compareVersions(a: string, b: string): -1 | 0 | 1 | null {
  const x = semver(a);
  const y = semver(b);
  if (!x || !y) return null;
  const sign = (n: number) => (n < 0 ? -1 : n > 0 ? 1 : 0);
  for (let i = 0; i < 3; i++) if (x.core[i] !== y.core[i]) return sign(x.core[i] - y.core[i]);
  if (!x.pre.length || !y.pre.length) return sign(y.pre.length - x.pre.length);
  for (let i = 0; i < Math.min(x.pre.length, y.pre.length); i++) {
    const [p, q] = [x.pre[i], y.pre[i]];
    if (p === q) continue;
    const [pn, qn] = [/^\d+$/.test(p), /^\d+$/.test(q)];
    if (pn && qn) return sign(+p - +q);
    if (pn !== qn) return pn ? -1 : 1;
    return p < q ? -1 : 1;
  }
  return sign(x.pre.length - y.pre.length);
}

/** The versions after `from`, up to `to` when given: what's new since. */
export function since(versions: readonly ChangelogVersion[], from: string, to?: string): ChangelogVersion[] {
  return versions.filter(
    (v) => compareVersions(v.version, from) === 1 && (to === undefined || compareVersions(v.version, to) !== 1),
  );
}

/**
 * Where a changelog link goes: its page on Halid's GitHub (a relative link is
 * to a file in the repository, as a change file writes it), or null for any
 * other site, which the app doesn't open.
 */
export function linkTarget(href: string): string | null {
  if (href.startsWith(`${REPO}/`)) return href;
  if (/^[a-z][a-z\d+.-]*:|^\/\/|^#/i.test(href)) return null;
  return `${REPO}/blob/main/${href.replace(/^(\.\/|\/)+/, '')}`;
}
