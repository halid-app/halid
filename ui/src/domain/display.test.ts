// The window's minimum and the high-contrast theme (NFR-ACC-01).
import { describe, expect, it } from 'vitest';
import tauri from '../../../app/tauri.conf.json';
import { isHighContrast, MIN_PAGE, onScreen } from './display';

describe('the display', () => {
  it('the window’s minimum at 100% is the smallest page the layout is made for', () => {
    const [main] = tauri.app.windows;
    expect({ width: main.minWidth, height: main.minHeight }).toEqual(MIN_PAGE);
  });

  it('brings a window past the screen’s edge back onto it, no further than it must (#748)', () => {
    // A MacBook's work area below a 32-point menu bar.
    const area = { x: 0, y: 32, width: 1512, height: 950 };
    expect(onScreen({ x: 100, y: 200, width: 1512, height: 950 }, area)).toEqual({ x: 0, y: 32 });
    expect(onScreen({ x: 400, y: 300, width: 960, height: 500 }, area)).toEqual({ x: 400, y: 300 });
    expect(onScreen({ x: 700, y: 600, width: 960, height: 500 }, area)).toEqual({ x: 552, y: 482 });
    expect(onScreen({ x: -50, y: 0, width: 960, height: 500 }, area)).toEqual({ x: 0, y: 32 });
    expect(onScreen({ x: 300, y: 300, width: 1920, height: 1000 }, area)).toEqual({ x: 0, y: 32 });
  });

  it('is high contrast when chosen, or under Auto when the system asks', () => {
    expect([true, false].map((more) => isHighContrast('auto', more))).toEqual([true, false]);
    expect([true, false].map((more) => isHighContrast('standard', more))).toEqual([false, false]);
    expect([true, false].map((more) => isHighContrast('highContrast', more))).toEqual([true, true]);
  });
});
