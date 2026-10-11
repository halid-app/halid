// Editing the file name template (FR-EXP-04; v7's TemplateField): where the
// token list opens, and what inserting a token does to the text. The
// template's grammar and errors are the core's (`name_preview`); this only
// edits text.
import type { TemplateProblem, TokenSpec } from '../backend/contract.gen';

export interface Completion {
  /** Where the open brace is. */
  start: number;
  /** What's typed after it. */
  query: string;
  /** The tokens that start with it, in the catalog's order. */
  matches: TokenSpec[];
}

/**
 * The token list for a caret: open while a `{` before it isn't closed and
 * only a name's letters follow it (`{ro` → roll). None when no token fits.
 */
export function completion(text: string, caret: number, tokens: readonly TokenSpec[]): Completion | null {
  const before = text.slice(0, caret);
  const start = before.lastIndexOf('{');
  if (start < 0) return null;
  const query = before.slice(start + 1);
  if (!/^[A-Za-z]*$/.test(query)) return null;
  const q = query.toLowerCase();
  const matches = tokens.filter((t) => t.name.toLowerCase().startsWith(q));
  return matches.length ? { start, query, matches } : null;
}

/** The token list: as typing opens it (`{`), opened on every token (Ctrl Space), or closed (Esc). */
export type TokenListState = 'typed' | 'all' | 'closed';

/** The token list on show: a `{`'s completion, or every token at the caret when opened so. */
export function tokenList(
  text: string,
  caret: number,
  tokens: readonly TokenSpec[],
  list: TokenListState,
): Completion | null {
  if (list === 'closed') return null;
  return (
    completion(text, caret, tokens) ??
    (list === 'all' && tokens.length ? { start: caret, query: '', matches: [...tokens] } : null)
  );
}

/**
 * The text with a token at the caret: replacing what an open brace has
 * typed (`{ro` → `{roll}`), or inserted whole. The caret after it.
 */
export function insertToken(text: string, caret: number, name: string): { text: string; caret: number } {
  const open = completion(text, caret, [{ token: 'roll', name, kind: 'text' }]);
  const start = open ? open.start : caret;
  // A `}` already after the caret closes it.
  const after = text.slice(caret).startsWith('}') ? text.slice(caret + 1) : text.slice(caret);
  const token = `{${name}}`;
  return { text: text.slice(0, start) + token + after, caret: start + token.length };
}

/** A path cut in the middle when long: "/Users/eva/Scans/2…8 portra/scan-2/export". */
export function middleCut(path: string, max = 44): string {
  if (path.length <= max) return path;
  const keep = max - 1;
  const head = Math.ceil(keep / 2);
  return `${path.slice(0, head)}…${path.slice(path.length - (keep - head))}`;
}

/** What's wrong with a template, in words (the core says which and where). */
export function problemText(p: TemplateProblem): string {
  switch (p.type) {
    case 'unknownToken':
      return `Unknown token {${p.name}}${p.suggestion ? ` — did you mean {${p.suggestion}}?` : ''}`;
    case 'unclosed':
      return 'A { is never closed';
    case 'strayClose':
      return 'A } has no {';
    case 'widthOnText':
      return `{${p.token}} is text: it takes no width`;
    case 'badWidth':
      return `{${p.token}} takes a width from 1 to 9, as {${p.token}:02}`;
    case 'empty':
      return 'The name comes out empty';
  }
}
