// Key labels for the UI, derived from the key map: hint lines, the shortcut
// sheet, palette hints, key caps and button labels never spell out a key.
import type { CommandRef } from '../commands';
import { formatKeys, isKeypad, isLetter, keyCaps } from './chord';
import { activeKeymap, type Binding } from './keymap';
import type { Scope } from './scopes';

/** Letters (vi-style keys), named keys, or Ctrl/Alt chords. */
export type Family = 'letter' | 'named' | 'ctrl';

export interface Selection {
  /** Only bindings live in these scopes (e.g. the hints of one screen). */
  scopes?: readonly Scope[];
  family?: Family;
  /** Just the primary (first) binding. */
  first?: boolean;
}

const familyOf = (b: Binding): Family => {
  const c = b.keys[0];
  return c.ctrl || c.alt ? 'ctrl' : isLetter(c) ? 'letter' : 'named';
};

const sameArgs = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

/** A bare command id matches all of its bindings; `{ command, args }` just the one with those arguments. */
const refers = (ref: CommandRef, b: Binding) =>
  typeof ref === 'string' ? ref === b.command : ref.command === b.command && sameArgs(ref.args, b.args);

/** The advertised bindings of these commands, in key-map order. */
export function bindingsFor(refs: readonly CommandRef[], sel: Selection = {}): Binding[] {
  const out = activeKeymap().filter(
    (b) =>
      b.hint &&
      (!sel.scopes || sel.scopes.includes(b.scope)) &&
      (!sel.family || familyOf(b) === sel.family) &&
      refs.some((r) => refers(r, b)),
  );
  return sel.first ? out.slice(0, 1) : out;
}

export interface TextOptions extends Selection {
  /** "1–9": the first and last key of the set; "Num pad" when they're all on it. */
  range?: boolean;
  /**
   * "WER SDF": commands given in pairs, the first key of each pair on one row
   * and the second on the next, as the correction block sits; "Num pad"
   * when they're all on it.
   */
  block?: boolean;
  /** Between keys; a space by default ("← → h l"). */
  separator?: string;
}

/** Named keys and chords first, then letters, as in "← → h l". */
const displayOrder = (bs: Binding[]) => [
  ...bs.filter((b) => familyOf(b) !== 'letter'),
  ...bs.filter((b) => familyOf(b) === 'letter'),
];

/** The keys of these commands as text: "← → h l", "gg G", "Ctrl I", "1–9", "WER SDF". */
export function keysText(refs: readonly CommandRef[], opts: TextOptions = {}): string {
  const bs = bindingsFor(refs, opts);
  if (!bs.length) return '';
  if ((opts.range || opts.block) && bs.every((b) => b.keys.every(isKeypad))) return 'Num pad';
  if (opts.block) {
    const row = (parity: number) =>
      refs
        .filter((_, i) => i % 2 === parity)
        .map((r) => keysText([r], { scopes: opts.scopes, first: true }))
        .join('');
    return `${row(0)} ${row(1)}`;
  }
  if (opts.range) return `${formatKeys(bs[0].keys)}–${formatKeys(bs[bs.length - 1].keys)}`;
  return displayOrder(bs)
    .map((b) => formatKeys(b.keys))
    .join(opts.separator ?? ' ');
}

/** A command's primary key: "↵", "Ctrl E", "?". Empty when it isn't bound. */
export const keyLabel = (ref: CommandRef, scopes?: readonly Scope[]) => keysText([ref], { scopes, first: true });

/** Key caps, one per key: ["Q", "A"], ["Ctrl", "⇧", "↵"]; a range is ["1", "…", "9"]. */
export function capsFor(refs: readonly CommandRef[], opts: Omit<TextOptions, 'separator'> = {}): string[] {
  const bs = bindingsFor(refs, opts);
  if (opts.range && bs.length > 1) return [...keyCaps(bs[0].keys), '…', ...keyCaps(bs[bs.length - 1].keys)];
  return displayOrder(bs).flatMap((b) => keyCaps(b.keys));
}

/** A command's other keys, for "(also Ctrl N, ↓)". */
export const alternates = (ref: CommandRef) =>
  bindingsFor([ref])
    .slice(1)
    .map((b) => formatKeys(b.keys))
    .join(', ');
