// Key labels for the UI, derived from the key map: hint lines, the shortcut
// sheet, palette hints, key caps and button labels never spell out a key.
import type { CommandRef } from '../commands';
import { ARROWS } from '../domain/region';
import { chordCaps, formatKeys, isKeypad, isLetter, keyCaps, modifierCap, parseKeys, type Chord } from './chord';
import { actionKey, activeKeymap, COARSE, type Binding } from './keymap';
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

/** A bare command id matches all of its bindings; `{ command, args }` just the one with those arguments. */
const refers = (ref: CommandRef, b: Binding) =>
  typeof ref === 'string' ? ref === b.command : actionKey({ ...ref, scope: b.scope }) === actionKey(b);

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
  /** Each command's primary key, in the order given: "↑ ↓" for previous and next, "⌘J / ⌘K". */
  each?: boolean;
  /** Between keys; a space by default ("← → h l"). */
  separator?: string;
}

/** Named keys and chords first, then letters, as in "← → h l". */
const displayOrder = (bs: Binding[]) => [
  ...bs.filter((b) => familyOf(b) !== 'letter'),
  ...bs.filter((b) => familyOf(b) === 'letter'),
];

const ARROW_CODES = ARROWS.map(({ key }) => parseKeys(key)[0].code);

/** Single chords, all with the same modifiers; null otherwise. */
function sameModifiers(bs: readonly Binding[]): Chord[] | null {
  const chords: Chord[] = bs.flatMap((b) => (b.keys.length === 1 ? [b.keys[0]] : []));
  const [c] = chords;
  if (!c || chords.length !== bs.length) return null;
  return chords.every((x) => x.ctrl === c.ctrl && x.alt === c.alt && x.shift === c.shift) ? chords : null;
}

/**
 * Caps for sets of keys that read better together: the four arrows under
 * the same modifiers ("Alt ⇧ arrows"), and symbol keys under Ctrl or Alt,
 * the modifiers once ("Ctrl = −").
 */
function collapsed(bs: readonly Binding[]): string[] | null {
  const chords = sameModifiers(bs);
  if (!chords || chords.length < 2) return null;
  const mods = chordCaps(chords[0]).slice(0, -1);
  if (chords.length === 4 && ARROW_CODES.every((code) => chords.some((x) => x.code === code)))
    return [...mods, 'arrows'];
  if ((chords[0].ctrl || chords[0].alt) && chords.every((x) => !x.code.startsWith('Key')))
    return [...mods, ...chords.map((x) => chordCaps(x).at(-1)!)];
  return null;
}

/** The keys of these commands as text: "← → h l", "gg G", "Ctrl I", "1–9", "WER SDF", "Alt arrows". */
export function keysText(refs: readonly CommandRef[], opts: TextOptions = {}): string {
  if (opts.each)
    return refs
      .map((r) => keysText([r], { scopes: opts.scopes, family: opts.family, first: true }))
      .filter(Boolean)
      .join(opts.separator ?? ' ');
  const bs = bindingsFor(refs, opts);
  if (!bs.length) return '';
  const together = !opts.first && !opts.block && !opts.range && collapsed(bs);
  if (together) return together.join(' ');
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

/**
 * Key caps, a list per key, each read as a whole: [["Q"], ["A"]],
 * [["Ctrl", "Z"], ["Ctrl", "⇧", "Z"]]. Keys that read better together are
 * one: [["Alt", "⇧", "arrows"]], [["Ctrl", "=", "−"]], a range [["1", "…", "9"]].
 */
export function capsFor(refs: readonly CommandRef[], opts: Omit<TextOptions, 'separator'> = {}): string[][] {
  const bs = bindingsFor(refs, opts);
  if (opts.range && bs.length > 1) return [[...keyCaps(bs[0].keys), '…', ...keyCaps(bs[bs.length - 1].keys)]];
  const together = !opts.first && collapsed(bs);
  if (together) return [together];
  return displayOrder(bs).map((b) => keyCaps(b.keys));
}

/** A focused control's keys (Edit's sidebar, Preferences), as its tooltips and footers name them. */
export function controlKeys() {
  const at: readonly Scope[] = ['controls', 'controlOptions'];
  return {
    move: keyLabel('control.focusNext', at),
    adjust: keysText(['control.increase', 'control.decrease'], { scopes: at }),
    type: keyLabel('control.enter', at),
    reset: keyLabel('control.reset', at),
    coarse: modifierCap(COARSE),
  };
}

/** The date picker's keys, as its footer names them: "arrows day · PgUp/PgDn month · ↵". */
export function dateKeys() {
  const move = (by: { days: number } | { months: number }): CommandRef => ({ command: 'date.move', args: by });
  return {
    day: keysText([move({ days: -1 }), move({ days: 1 }), move({ days: -7 }), move({ days: 7 })]),
    month: keysText([move({ months: -1 }), move({ months: 1 })], { separator: '/' }),
    pick: keyLabel('date.pick'),
  };
}

/** A command's other keys, for "(also Ctrl N, ↓)". */
export const alternates = (ref: CommandRef) =>
  bindingsFor([ref])
    .slice(1)
    .map((b) => formatKeys(b.keys))
    .join(', ');
