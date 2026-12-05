// NFR-ACC-01 on the real app: 200% is the webview's zoom, which Edit's 100% divides out.
import { browser, expect } from '@wdio/globals';
import { MIN_PAGE } from '../src/domain/display';
import { dispatch } from './app';

const page = () => browser.execute(() => ({ width: innerWidth, ratio: devicePixelRatio }));

const scale = (value: '100' | '200') =>
  dispatch({ type: 'setPreference', control: 'uiScale', op: { type: 'set', value } });

describe('the UI scale', () => {
  let opened: { x: number; y: number; width: number; height: number };
  before(async () => {
    // At 200% the window's minimum doubles, as far as the screen goes; a window that wide keeps its width.
    opened = await browser.getWindowRect();
    // On the screen: macOS may fit a window wider than it back on it at any time (#668).
    const room = await browser.execute(() => ({
      left: (screen as Screen & { availLeft: number }).availLeft,
      width: screen.availWidth,
    }));
    await browser.setWindowRect(room.left, opened.y, Math.min(MIN_PAGE.width * 2, room.width), opened.height);
  });
  after(async () => {
    // The tests after this one see the app as it was.
    await scale('100');
    await browser.setWindowRect(opened.x, opened.y, opened.width, opened.height);
  });

  it('at 200%, the pixel ratio is twice and the page about half as wide', async () => {
    const at100 = await page();
    await scale('200');
    await browser.waitUntil(async () => (await page()).ratio > at100.ratio * 1.5, {
      timeoutMsg: 'the pixel ratio never changed',
    });
    const at200 = await page();
    expect(at200.ratio).toBeCloseTo(at100.ratio * 2, 1);
    // Half, to the pixel an odd width rounds.
    expect(Math.abs(at200.width - at100.width / 2)).toBeLessThanOrEqual(1);
    await scale('100');
    await browser.waitUntil(async () => (await page()).ratio < at100.ratio * 1.1, { timeoutMsg: 'it never came back' });
    expect((await page()).ratio).toBeCloseTo(at100.ratio, 2);
    // The window keeps the size it has.
    expect((await page()).width).toBeGreaterThanOrEqual(at100.width);
  });
});
