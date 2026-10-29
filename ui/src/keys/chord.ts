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

const NAMED: Record<string, string> = {
  Enter: 'Enter',
  Space: 'Space',
  Esc: 'Escape',
  Escape: 'Escape',
  Backspace: 'Backspace',
  Delete: 'Delete',
  ...Object.fromEntries(Array.from({ length: 12 }, (_, i) => [`F${i + 1}`, `F${i + 1}`])),
  Tab: 'Tab',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  Up: 'ArrowUp',
  Down: 'ArrowDown',
  Left: 'ArrowLeft',
  Right: 'ArrowRight',
  '[': 'BracketLeft',
  ']': 'BracketRight',
  '\\': 'Backslash',
  '=': 'Equal',
  '-': 'Minus',
  '/': 'Slash',
  ';': 'Semicolon',
  ',': 'Comma',
  '.': 'Period',
};

/** The numeric keypad (§7.3): `Num0`…`Num9`, and these. */
const NUMPAD: Record<string, string> = {
  NumAdd: 'NumpadAdd',
  NumSubtract: 'NumpadSubtract',
  NumDecimal: 'NumpadDecimal',
  NumMultiply: 'NumpadMultiply',
  NumDivide: 'NumpadDivide',
  NumEnter: 'NumpadEnter',
};

/** Shifted symbols, written as the symbol (US positions): ":" is Shift+;. */
const SHIFTED: Record<string, string> = { ':': 'Semicolon', '?': 'Slash' };

function parseChord(text: string): Chord {
  const parts = text.split('+');
  const key = parts.pop()!;
  const mods = new Set(parts);
  for (const m of mods) if (!MODIFIERS.includes(m as Modifier)) throw new Error(`Unknown modifier "${m}" in "${text}"`);
  let code: string;
  let shift = mods.has('Shift');
  if (SHIFTED[key]) {
    code = SHIFTED[key];
    shift = true;
  } else if (/^[A-Za-z]$/.test(key)) {
    code = `Key${key.toUpperCase()}`;
    if (key !== key.toUpperCase()) return { code, ctrl: mods.has('Ctrl'), shift, alt: mods.has('Alt'), lower: true };
  } else if (/^[0-9]$/.test(key)) code = `Digit${key}`;
  else if (/^Num[0-9]$/.test(key)) code = `Numpad${key.slice(3)}`;
  else if (NUMPAD[key]) code = NUMPAD[key];
  else if (NAMED[key]) code = NAMED[key];
  else throw new Error(`Unknown key "${key}" in "${text}"`);
  return { code, ctrl: mods.has('Ctrl'), shift, alt: mods.has('Alt') };
}

/**
 * Parse keymap notation: "Q", "Shift+Enter", "Ctrl+[", "?", or a sequence
 * "g g". A letter matches either case; how it is written is how it prints.
 */
export const parseKeys = (text: string): KeySequence => text.trim().split(/\s+/).map(parseChord);

/** A code's name in the notation, the first that names it ("Esc", not "Escape"). */
const NAME_OF: Record<string, string> = Object.fromEntries(
  Object.entries({ ...NAMED, ...NUMPAD })
    .reverse()
    .map(([name, code]) => [code, name]),
);

/** A chord in keymap notation, as `parseKeys` reads it: "Ctrl+Shift+E", "Alt+Left", "Num7". Null for a key it has no name for. */
export function chordNotation(c: Chord): string | null {
  const key =
    /^Key([A-Z])$/.exec(c.code)?.[1] ??
    /^Digit(\d)$/.exec(c.code)?.[1] ??
    (/^Numpad(\d)$/.exec(c.code) ? `Num${c.code.slice(6)}` : NAME_OF[c.code]);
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

// ---- display ----------------------------------------------------------------

const GLYPHS: Record<string, string> = {
  Enter: '↵',
  Backspace: '⌫',
  Escape: 'Esc',
  Space: 'Space',
  F2: 'F2',
  Delete: 'Del',
  Tab: 'Tab',
  Home: 'Home',
  End: 'End',
  PageUp: 'PgUp',
  PageDown: 'PgDn',
  ArrowUp: '↑',
  ArrowDown: '↓',
  ArrowLeft: '←',
  ArrowRight: '→',
  BracketLeft: '[',
  BracketRight: ']',
  Backslash: '\\',
  Equal: '=',
  Minus: '−',
  Slash: '/',
  Semicolon: ';',
  Comma: ',',
  Period: '.',
};
const SHIFTED_GLYPHS: Record<string, string> = { Semicolon: ':', Slash: '?' };
/** Keypad keys print as "Num 7", "Num +" (FR-KEY-03). */
const NUMPAD_GLYPHS: Record<string, string> = {
  NumpadAdd: '+',
  NumpadSubtract: '−',
  NumpadDecimal: '.',
  NumpadMultiply: '*',
  NumpadDivide: '/',
  NumpadEnter: 'Enter',
};

/** A modifier on its own, as the platform writes it: "⇧" for "hold Shift for ×4", "Ctrl" or "⌘". */
export const modifierCap = (m: Modifier) => (isMac() ? MAC_CAPS : MODIFIER_CAPS)[m];

/** Is this chord on the numeric keypad? */
export const isKeypad = (c: Chord) => c.code.startsWith('Numpad');

/** Is this chord a plain letter (a vi-style key), rather than a named key? */
export const isLetter = (c: Chord) => c.code.startsWith('Key') && !c.ctrl && !c.alt;

/** Key caps for one chord, e.g. ["Ctrl", "⇧", "↵"], ["?"], ["G"]. */
export function chordCaps(c: Chord): string[] {
  const letter = /^Key([A-Z])$/.exec(c.code)?.[1];
  const digit = /^Digit(\d)$/.exec(c.code)?.[1];
  const keypad = /^Numpad(\d)$/.exec(c.code)?.[1] ?? NUMPAD_GLYPHS[c.code];
  let key: string;
  let shift = c.shift;
  if (keypad) key = `Num ${keypad}`;
  else if (letter) {
    key = c.lower && isLetter(c) && !shift ? letter.toLowerCase() : letter;
    // A vi-style letter's capital shows Shift ("G", written Shift+g). A
    // letter written as a capital is plain, so with Shift it says so ("⇧C"),
    // as it does with Ctrl ("Ctrl ⇧Z").
    if (isLetter(c) && c.lower) shift = false;
  } else if (shift && SHIFTED_GLYPHS[c.code]) {
    key = SHIFTED_GLYPHS[c.code];
    shift = false;
  } else key = digit ?? GLYPHS[c.code] ?? c.code;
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
