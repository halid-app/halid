// NFR-ACC-01 on the real app: 200% is the webview's zoom, which Edit's 100% divides out.
import { browser, expect } from '@wdio/globals';
import { MIN_PAGE } from '../src/domain/display';
import { dispatch } from './app';

// Beside the window's own width, which a tiling window manager changes as it likes (#737).
const page = () =>
  browser.execute(async () => {
    const tauri = window.__TAURI_INTERNALS__;
    const inner = (await tauri.invoke('plugin:window|inner_size', { label: 'main' })) as { width: number };
    const factor = (await tauri.invoke('plugin:window|scale_factor', { label: 'main' })) as number;
    return { width: innerWidth, ratio: devicePixelRatio, window: inner.width / factor };
  });

const scale = (value: '100' | '200') =>
  dispatch({ type: 'setPreference', control: 'uiScale', op: { type: 'set', value } });

describe('the UI scale', () => {
  let opened: { x: number; y: number; width: number; height: number };
  before(async () => {
    opened = await browser.getWindowRect();
  });
  after(async () => {
    // The tests after this one see the app as it was: 200% may have grown the window.
    await scale('100');
    await browser.setWindowRect(opened.x, opened.y, opened.width, opened.height);
  });

  it('at 200%, the pixel ratio is twice and the page half as wide as the window', async () => {
    const at100 = await page();
    expect(Math.abs(at100.width - at100.window)).toBeLessThanOrEqual(1);
    await scale('200');
    await browser.waitUntil(async () => (await page()).ratio > at100.ratio * 1.5, {
      timeoutMsg: 'the pixel ratio never changed',
    });
    // The window grows to its 200% minimum, as far as the screen goes, after the zoom.
    const least = await browser.execute((wide) => Math.min(wide, screen.availWidth), MIN_PAGE.width * 2);
    await browser.waitUntil(async () => (await page()).window >= least, {
      timeoutMsg: 'the window never grew to its 200% minimum',
    });
    const at200 = await page();
    expect(at200.ratio).toBeCloseTo(at100.ratio * 2, 1);
    // Half, to the pixel an odd width rounds.
    expect(Math.abs(at200.width - at200.window / 2)).toBeLessThanOrEqual(1);
    await scale('100');
    await browser.waitUntil(async () => (await page()).ratio < at100.ratio * 1.1, { timeoutMsg: 'it never came back' });
    const back = await page();
    expect(back.ratio).toBeCloseTo(at100.ratio, 2);
    expect(Math.abs(back.width - back.window)).toBeLessThanOrEqual(1);
  });
});
