import { describe, expect, it } from 'vitest';
import type { TokenSpec } from '../backend/contract.gen';
import { completion, insertToken, middleCut } from './template';

const TOKENS: TokenSpec[] = [
  { token: 'original', name: 'original', kind: 'text' },
  { token: 'roll', name: 'roll', kind: 'text' },
  { token: 'frame', name: 'frame', kind: 'number' },
  { token: 'scanDate', name: 'scanDate', kind: 'text' },
];

describe('template editing', () => {
  it('opens the token list after an unclosed brace, filtered by what follows it', () => {
    expect(completion('{roll}_{', 8, TOKENS)?.matches.map((t) => t.name)).toEqual([
      'original',
      'roll',
      'frame',
      'scanDate',
    ]);
    expect(completion('{roll}_{s', 9, TOKENS)).toEqual({ start: 7, query: 's', matches: [TOKENS[3]] });
    expect(completion('{roll}', 6, TOKENS)).toBeNull();
    expect(completion('{frame:0', 8, TOKENS)).toBeNull();
    expect(completion('{xyz', 4, TOKENS)).toBeNull();
    expect(completion('plain', 3, TOKENS)).toBeNull();
  });

  it('inserts a token where the brace opened, or at the caret', () => {
    expect(insertToken('{roll}_{fr', 10, 'frame')).toEqual({ text: '{roll}_{frame}', caret: 14 });
    expect(insertToken('{roll}_{fr}', 10, 'frame')).toEqual({ text: '{roll}_{frame}', caret: 14 });
    expect(insertToken('a_b', 2, 'roll')).toEqual({ text: 'a_{roll}b', caret: 8 });
  });

  it('cuts a long path in the middle', () => {
    expect(middleCut('/short')).toBe('/short');
    const cut = middleCut('/Users/eva/Scans/2026-08 portra/scan-2/export', 30);
    expect(cut).toHaveLength(30);
    expect(cut.startsWith('/Users/eva/Sca') && cut.endsWith('n-2/export') && cut.includes('…')).toBe(true);
  });
});
