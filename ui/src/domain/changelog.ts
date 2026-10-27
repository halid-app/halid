// The changelog (NFR-DIST-02): CHANGELOG.md as Knope writes it, read into
// versions for Help's What's new, the first start after an update, and the
// update's notes. Its Markdown is a small, known subset: version, section and
// change headings, lists, paragraphs, **bold**, *italic*, `code` and links,
// which show as their text (a relative link means nothing in the app).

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

/** A version's lines as blocks: section and change headings, list items and paragraphs. */
export type Block = { kind: 'section' | 'change' | 'item' | 'para'; text: string };

export function blocks(lines: readonly string[]): Block[] {
  const out: Block[] = [];
  let open: Block | null = null;
  for (const line of lines) {
    if (!line.trim()) {
      open = null;
    } else if (line.startsWith('#### ')) {
      out.push({ kind: 'change', text: line.slice(5).trim() });
      open = null;
    } else if (line.startsWith('### ')) {
      out.push({ kind: 'section', text: line.slice(4).trim() });
      open = null;
    } else if (/^[-*] /.test(line)) {
      open = { kind: 'item', text: line.slice(2).trim() };
      out.push(open);
    } else if (open) {
      open.text += ` ${line.trim()}`;
    } else {
      open = { kind: 'para', text: line.trim() };
      out.push(open);
    }
  }
  return out;
}

/** A piece of a line, plain or styled. */
export type Span = { text: string; style?: 'bold' | 'italic' | 'code' };

const INLINE = /(\*\*[^*]+\*\*|\*[^*\s][^*]*\*|`[^`]+`|\[[^\]]+\]\([^)]*\))/g;

export function spans(text: string): Span[] {
  return text
    .split(INLINE)
    .filter(Boolean)
    .map((part): Span => {
      if (part.startsWith('**') && part.endsWith('**') && part.length > 4)
        return { text: part.slice(2, -2), style: 'bold' };
      if (part.startsWith('`') && part.endsWith('`') && part.length > 2)
        return { text: part.slice(1, -1), style: 'code' };
      if (part.startsWith('[') && part.endsWith(')')) return { text: part.slice(1, part.indexOf('](')) };
      if (part.startsWith('*') && part.endsWith('*') && part.length > 2)
        return { text: part.slice(1, -1), style: 'italic' };
      return { text: part };
    });
}
