// Labels made from the key map (FR-KEY-06): nothing spells out a key.
import { describe, expect, it } from 'vitest';
import { controlKeys, dateKeys } from './describe';

describe('labels made from the key map (FR-KEY-06)', () => {
  it('names a focused control’s keys and the date picker’s', () => {
    expect(controlKeys()).toEqual({ move: 'Tab', adjust: '↑ ↓', type: '↵', reset: '⌫', coarse: '⇧' });
    expect(dateKeys()).toEqual({ day: 'arrows', month: 'PgUp/PgDn', pick: '↵' });
  });
});
