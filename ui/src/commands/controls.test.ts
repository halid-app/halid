import { describe, expect, it } from 'vitest';
import { controlStops } from './controls';

describe('a round’s stops', () => {
  it('leaves out a disabled control and one out of Tab', () => {
    const root = document.createElement('div');
    root.innerHTML = `
      <button data-ctl="on"></button>
      <button data-ctl="off" disabled></button>
      <div data-ctl="out" tabindex="-1"></div>
      <div data-ctl="slider" tabindex="0"></div>`;
    expect(controlStops(root).map((el) => el.dataset.ctl)).toEqual(['on', 'slider']);
  });
});
