import { describe, expect, it } from 'vitest';
import { useData } from '../store/data';
import { choiceLabel, CONTROLS, UNITS } from './controls';

describe('controls', () => {
  it('has words for every control the catalog declares, and for each of its choices', () => {
    const { controls } = useData.getState().catalog;
    expect(controls.length).toBe(Object.keys(CONTROLS).length);
    for (const spec of controls) {
      expect(CONTROLS[spec.control].label, spec.control).toBeTruthy();
      if (spec.kind.type === 'choice')
        for (const c of spec.kind.choices) expect(choiceLabel(spec.control, c), `${spec.control}: ${c}`).toBeTruthy();
      if (spec.kind.type === 'range') expect(UNITS[spec.kind.unit]).toBeTruthy();
    }
  });
});
