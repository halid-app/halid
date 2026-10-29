// The display (NFR-ACC-01): the window's minimum at 100% is the page the
// layout is made for, and when a theme is high contrast.
import { describe, expect, it } from 'vitest';
import tauri from '../../../app/tauri.conf.json';
import { isHighContrast, MIN_PAGE } from './display';

describe('the display', () => {
  it('the window’s minimum at 100% is the smallest page the layout is made for', () => {
    const [main] = tauri.app.windows;
    expect({ width: main.minWidth, height: main.minHeight }).toEqual(MIN_PAGE);
  });

  it('is high contrast when chosen, or under Auto when the system asks', () => {
    expect([true, false].map((more) => isHighContrast('auto', more))).toEqual([true, false]);
    expect([true, false].map((more) => isHighContrast('standard', more))).toEqual([false, false]);
    expect([true, false].map((more) => isHighContrast('highContrast', more))).toEqual([true, true]);
  });
});
