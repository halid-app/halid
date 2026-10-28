// Key chords: parsing the keymap's notation, matching KeyboardEvents, and
// formatting for display. Chords match the physical key (`KeyboardEvent.code`,
// SPEC FR-KEY-01), so the same keys work on QWERTY, AZERTY and QWERTZ.
import { isMac } from './platform';

export interface Chord {
  /** `KeyboardEvent.code`, e.g. "KeyQ", "Enter", "BracketLeft". */
  code: string;
  /** Ctrl, or Cmd on macOS. */
  ctrl: boolean;
  shift: boolean;
  alt: boolean;
  /** Printed in lower case, as written in the key map: vi-style keys such as `h j k l`, `gg`. */
  lower?: true;
}

/** A binding's keys: one chord, or a sequence such as `g g`. */
export type KeySequence = readonly Chord[];

export type Modifier = 'Ctrl' | 'Shift' | 'Alt';

const MODIFIERS: readonly Modifier[] = ['Ctrl', 'Alt', 'Shift'];
const MODIFIER_CAPS: Record<Modifier, string> = { Ctrl: 'Ctrl', Alt: 'Alt', Shift: '⇧' };
/** macOS's: a Ctrl binding is pressed with ⌘. */
const MAC_CAPS: Record<Modifier, string> = { Ctrl: '⌘', Alt: '⌥', Shift: '⇧' };

/**
 * Every key the notation names but the letters: its name, its code, and
 * its key cap when that isn't its name. A code's first name is the one it
 * is written back as ("Esc", not "Escape").
 */
const KEYS: readonly { name: string; code: string; cap?: string }[] = [
  { name: 'Enter', code: 'Enter', cap: '↵' },
  { name: 'Space', code: 'Space' },
  { name: 'Esc', code: 'Escape' },
  { name: 'Escape', code: 'Escape' },
  { name: 'Backspace', code: 'Backspace', cap: '⌫' },
  { name: 'Delete', code: 'Delete', cap: 'Del' },
  ...Array.from({ length: 12 }, (_, i) => ({ name: `F${i + 1}`, code: `F${i + 1}` })),
  { name: 'Tab', code: 'Tab' },
  { name: 'Home', code: 'Home' },
  { name: 'End', code: 'End' },
  { name: 'PageUp', code: 'PageUp', cap: 'PgUp' },
  { name: 'PageDown', code: 'PageDown', cap: 'PgDn' },
  { name: 'Up', code: 'ArrowUp', cap: '↑' },
  { name: 'Down', code: 'ArrowDown', cap: '↓' },
  { name: 'Left', code: 'ArrowLeft', cap: '←' },
  { name: 'Right', code: 'ArrowRight', cap: '→' },
  { name: '[', code: 'BracketLeft' },
  { name: ']', code: 'BracketRight' },
  { name: '\\', code: 'Backslash' },
  { name: '=', code: 'Equal' },
  { name: '-', code: 'Minus', cap: '−' },
  { name: '/', code: 'Slash' },
  { name: ';', code: 'Semicolon' },
  { name: ',', code: 'Comma' },
  { name: '.', code: 'Period' },
  ...Array.from({ length: 10 }, (_, i) => ({ name: String(i), code: `Digit${i}` })),
  // The numeric keypad (§7.3), whose caps say so: "Num 7", "Num +" (FR-KEY-03).
  ...Array.from({ length: 10 }, (_, i) => ({ name: `Num${i}`, code: `Numpad${i}`, cap: `Num ${i}` })),
  { name: 'NumAdd', code: 'NumpadAdd', cap: 'Num +' },
  { name: 'NumSubtract', code: 'NumpadSubtract', cap: 'Num −' },
  { name: 'NumDecimal', code: 'NumpadDecimal', cap: 'Num .' },
  { name: 'NumMultiply', code: 'NumpadMultiply', cap: 'Num *' },
  { name: 'NumDivide', code: 'NumpadDivide', cap: 'Num /' },
  { name: 'NumEnter', code: 'NumpadEnter', cap: 'Num Enter' },
];

const CODE_OF = new Map(KEYS.map((k) => [k.name, k.code]));

/** By code, what the first key with that code says: a Map keeps the last, so the keys go in reversed. */
const byCode = (value: (k: (typeof KEYS)[number]) => string) =>
  new Map([...KEYS].reverse().map((k) => [k.code, value(k)]));

/** Shifted symbols, written as the symbol (US positions): ":" is Shift+;. */
const SHIFTED = new Map([
  [':', 'Semicolon'],
  ['?', 'Slash'],
]);

function parseChord(text: string): Chord {
  const parts = text.split('+');
  const key = parts.pop()!;
  const mods = new Set(parts);
  for (const m of mods) if (!MODIFIERS.includes(m as Modifier)) throw new Error(`Unknown modifier "${m}" in "${text}"`);
  let code: string | undefined;
  let shift = mods.has('Shift');
  if (SHIFTED.has(key)) {
    code = SHIFTED.get(key);
    shift = true;
  } else if (/^[A-Za-z]$/.test(key)) {
    code = `Key${key.toUpperCase()}`;
    if (key !== key.toUpperCase()) return { code, ctrl: mods.has('Ctrl'), shift, alt: mods.has('Alt'), lower: true };
  } else code = CODE_OF.get(key);
  if (!code) throw new Error(`Unknown key "${key}" in "${text}"`);
  return { code, ctrl: mods.has('Ctrl'), shift, alt: mods.has('Alt') };
}

/**
 * Parse keymap notation: "Q", "Shift+Enter", "Ctrl+[", "?", or a sequence
 * "g g". A letter matches either case; how it is written is how it prints.
 */
export const parseKeys = (text: string): KeySequence => text.trim().split(/\s+/).map(parseChord);

/** A code's name in the notation, the first that names it ("Esc", not "Escape"). */
const NAME_OF = byCode((k) => k.name);

/** A chord in keymap notation, as `parseKeys` reads it: "Ctrl+Shift+E", "Alt+Left", "Num7". Null for a key it has no name for. */
export function chordNotation(c: Chord): string | null {
  const key = /^Key([A-Z])$/.exec(c.code)?.[1] ?? NAME_OF.get(c.code);
  if (!key) return null;
  return [...(c.ctrl ? ['Ctrl'] : []), ...(c.alt ? ['Alt'] : []), ...(c.shift ? ['Shift'] : []), key].join('+');
}

const MODIFIER_CODES = /^(Shift|Control|Alt|Meta|OS)(Left|Right)?$/;

/** The chord a keydown or keyup event represents; null for a bare modifier. */
export function chordFromEvent(e: KeyboardEvent): Chord | null {
  if (!e.code || MODIFIER_CODES.test(e.code)) return null;
  return { code: e.code, ctrl: e.ctrlKey || e.metaKey, shift: e.shiftKey, alt: e.altKey };
}

export const sameChord = (a: Chord, b: Chord) =>
  a.code === b.code && a.ctrl === b.ctrl && a.shift === b.shift && a.alt === b.alt;

/** The flag a modifier sets on a chord. */
const FLAG = { Ctrl: 'ctrl', Shift: 'shift', Alt: 'alt' } as const satisfies Record<Modifier, keyof Chord>;

/** `c` with `m` held too. */
export const withModifier = (c: Chord, m: Modifier): Chord => ({ ...c, [FLAG[m]]: true });

/** Whether `c` is pressed with `m` held. */
export const holds = (c: Chord, m: Modifier) => c[FLAG[m]];

// ---- display ----------------------------------------------------------------

/** A code's key cap: its first key's ("Esc", "Num +", "−" for Minus). */
const CAP_OF = byCode((k) => k.cap ?? k.name);
/** A shifted symbol's code, with Shift, prints as the symbol: ":", not "⇧;". */
const SHIFTED_CAPS = new Map([...SHIFTED].map(([symbol, code]) => [code, symbol]));

/** A modifier on its own, as the platform writes it: "⇧" for "hold Shift for ×4", "Ctrl" or "⌘". */
export const modifierCap = (m: Modifier) => (isMac() ? MAC_CAPS : MODIFIER_CAPS)[m];

/** Is this chord on the numeric keypad? */
export const isKeypad = (c: Chord) => c.code.startsWith('Numpad');

/** Is this chord a plain letter (a vi-style key), rather than a named key? */
export const isLetter = (c: Chord) => c.code.startsWith('Key') && !c.ctrl && !c.alt;

/** Key caps for one chord, e.g. ["Ctrl", "⇧", "↵"], ["?"], ["G"]. */
export function chordCaps(c: Chord): string[] {
  const letter = /^Key([A-Z])$/.exec(c.code)?.[1];
  const symbol = SHIFTED_CAPS.get(c.code);
  let key: string;
  let shift = c.shift;
  if (letter) {
    key = c.lower && isLetter(c) && !shift ? letter.toLowerCase() : letter;
    // A vi-style letter's capital shows Shift ("G", written Shift+g). A
    // letter written as a capital is plain, so with Shift it says so ("⇧C"),
    // as it does with Ctrl ("Ctrl ⇧Z").
    if (isLetter(c) && c.lower) shift = false;
  } else if (shift && symbol) {
    key = symbol;
    shift = false;
  } else key = CAP_OF.get(c.code) ?? c.code;
  const mods: Modifier[] = [
    ...(c.ctrl ? (['Ctrl'] as const) : []),
    ...(c.alt ? (['Alt'] as const) : []),
    ...(shift ? (['Shift'] as const) : []),
  ];
  return [...mods.map(modifierCap), key];
}

const isWord = (cap: string) => cap.length > 1;

/** One chord as text: "Ctrl I", "⇧↵", "⇧ Tab", "⌘⇧E" (a symbol hugs a modifier's symbol; words get a space). */
function formatChord(c: Chord): string {
  const caps = chordCaps(c);
  return caps.reduce(
    (out, cap, i) => (i === 0 ? cap : out + (isWord(caps[i - 1]) || isWord(cap) ? ' ' : '') + cap),
    '',
  );
}

/** A sequence as text: letters run together ("gg"), anything else is spaced. */
export const formatKeys = (seq: KeySequence) =>
  seq.every((c) => isLetter(c)) ? seq.map(formatChord).join('') : seq.map(formatChord).join(' ');

/** Key caps for a whole sequence ("g g" → ["g", "g"]). */
export const keyCaps = (seq: KeySequence) => seq.flatMap(chordCaps);
