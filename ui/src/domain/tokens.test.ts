import { describe, expect, it } from 'vitest';
import { useData } from '../store/data';
import { TOKENS } from './tokens';

describe('tokens', () => {
  it('has words for every token the catalog declares', () => {
    const { tokens } = useData.getState().catalog;
    expect(tokens.map((t) => t.token).sort()).toEqual(Object.keys(TOKENS).sort());
    for (const t of tokens) expect(TOKENS[t.token].help, t.token).toBeTruthy();
  });
});
