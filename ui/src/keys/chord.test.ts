import { describe, expect, it } from 'vitest';
import { chordFromEvent, chordNotation, formatKeys, keyCaps, parseKeys, sameChord } from './chord';
import { LETTERS, NUMPAD } from './keymap';
import { writeKeysAsMac } from './platform';

const one = (text: string) => parseKeys(text)[0];

describe('parseKeys', () => {
  it('reads letters, digits, named keys and modifiers as physical keys', () => {
    expect(one('Q')).toEqual({ code: 'KeyQ', ctrl: false, shift: false, alt: false });
    expect(one('5')).toMatchObject({ code: 'Digit5' });
    expect(one('Ctrl+Shift+Enter')).toEqual({ code: 'Enter', ctrl: true, shift: true, alt: false });
    expect(one('Ctrl+[')).toMatchObject({ code: 'BracketLeft', ctrl: true });
  });

  it('writes shifted symbols as the symbol', () => {
    expect(one(':')).toEqual({ code: 'Semicolon', ctrl: false, shift: true, alt: false });
    expect(one('?')).toMatchObject({ code: 'Slash', shift: true });
  });

  it('matches letters in either case', () => {
    expect(sameChord(one('j'), one('J'))).toBe(true);
  });

  it('reads sequences', () => {
    expect(parseKeys('g g').map((c) => c.code)).toEqual(['KeyG', 'KeyG']);
  });

  it('rejects what it does not know', () => {
    expect(() => parseKeys('Hyper+Q')).toThrow(/modifier/);
    expect(() => parseKeys('Ctrl+§')).toThrow(/key/);
  });
});

describe('chordFromEvent', () => {
  it('matches by code, Cmd counts as Ctrl, bare modifiers are no chord', () => {
    const e = new KeyboardEvent('keydown', { key: 'a', code: 'KeyQ', metaKey: true });
    expect(sameChord(chordFromEvent(e)!, one('Ctrl+Q'))).toBe(true);
    expect(chordFromEvent(new KeyboardEvent('keydown', { key: 'Shift', code: 'ShiftLeft', shiftKey: true }))).toBe(
      null,
    );
  });
});

describe('display', () => {
  it.each([
    ['Enter', '↵'],
    ['Shift+Enter', '⇧↵'],
    ['Shift+Tab', '⇧ Tab'],
    ['Ctrl+I', 'Ctrl I'],
    ['Ctrl+[', 'Ctrl ['],
    ['?', '?'],
    [':', ':'],
    ['h', 'h'],
    ['H', 'H'],
    ['Shift+g', 'G'],
    ['Ctrl+k', 'Ctrl K'],
    ['Ctrl+Shift+Z', 'Ctrl ⇧Z'],
    ['g g', 'gg'],
    ['Backspace', '⌫'],
    ['Space', 'Space'],
  ])('%s prints as %s', (keys, text) => expect(formatKeys(parseKeys(keys))).toBe(text));

  it('splits caps per key', () => {
    expect(keyCaps(parseKeys('Ctrl+Shift+Enter'))).toEqual(['Ctrl', '⇧', '↵']);
    expect(keyCaps(parseKeys('g g'))).toEqual(['g', 'g']);
  });
});

describe('on macOS (FR-KEY-03)', () => {
  it('writes ⌘ ⌥ ⇧, a symbol hugging its modifiers', () => {
    writeKeysAsMac(true);
    try {
      expect(keyCaps(parseKeys('Ctrl+Shift+E'))).toEqual(['⌘', '⇧', 'E']);
      expect(formatKeys(parseKeys('Ctrl+Shift+E'))).toBe('⌘⇧E');
      expect(formatKeys(parseKeys('Alt+Left'))).toBe('⌥←');
      expect(formatKeys(parseKeys('Ctrl+Backspace'))).toBe('⌘⌫');
      expect(formatKeys(parseKeys('Shift+Tab'))).toBe('⇧ Tab');
    } finally {
      writeKeysAsMac(false);
    }
    expect(formatKeys(parseKeys('Ctrl+Shift+E'))).toBe('Ctrl ⇧E');
  });
});

describe('chordNotation', () => {
  it('writes every preset key back as parseKeys reads it', () => {
    for (const keymap of [LETTERS, NUMPAD])
      for (const b of keymap)
        for (const c of b.keys) {
          const text = chordNotation(c);
          expect(text, b.command).not.toBeNull();
          expect(sameChord(parseKeys(text!)[0], c), text!).toBe(true);
        }
    expect(chordNotation({ code: 'KeyE', ctrl: true, shift: true, alt: false })).toBe('Ctrl+Shift+E');
    expect(chordNotation({ code: 'Escape', ctrl: false, shift: false, alt: false })).toBe('Esc');
    expect(chordNotation({ code: 'F5', ctrl: false, shift: false, alt: true })).toBe('Alt+F5');
    expect(chordNotation({ code: 'IntlBackslash', ctrl: false, shift: false, alt: false })).toBeNull();
  });
});
