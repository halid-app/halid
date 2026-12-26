// Labels made from the key map (FR-KEY-06): nothing spells out a key.
import { describe, expect, it } from 'vitest';
import { controlKeys, dateKeys, keysText } from './describe';

describe('labels made from the key map (FR-KEY-06)', () => {
  it('names a focused control’s keys and the date picker’s', () => {
    expect(controlKeys()).toEqual({ move: 'Tab', adjust: '↑ ↓', type: '0–9', reset: '⌫', coarse: '⇧' });
    expect(dateKeys()).toEqual({ day: 'arrows', month: 'PgUp/PgDn', pick: '↵' });
  });

  it('names each command’s primary key, in the order given', () => {
    expect(keysText(['help.previous', 'help.next'], { each: true })).toBe('↑ ↓');
    expect(keysText(['palette.next', 'palette.previous'], { each: true, separator: ' / ' })).toBe('Ctrl J / Ctrl K');
  });
});
