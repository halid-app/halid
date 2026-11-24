// The UI's scale on the real app (NFR-ACC-01): Preferences' 200% is the
// webview's zoom, so the page has twice the pixel ratio and about half the
// CSS width. Edit's 100% divides by that ratio (domain/zoom.ts), so it stays
// one image pixel per screen pixel at every scale.
import { browser, expect } from '@wdio/globals';
import { MIN_PAGE } from '../src/domain/display';
import { dispatch } from './app';

const page = () => browser.execute(() => ({ width: innerWidth, ratio: devicePixelRatio }));

const scale = (value: '100' | '200') =>
  dispatch({ type: 'setPreference', control: 'uiScale', op: { type: 'set', value } });

describe('the UI scale', () => {
  let opened: { width: number; height: number };
  before(async () => {
    // At 200% the window's minimum is twice the page's, as far as the screen allows. A window
    // already that wide keeps its width, so the page is half as wide; one narrower would grow,
    // and does whenever the window opens at its minimum.
    opened = await browser.getWindowSize();
    await browser.setWindowSize(MIN_PAGE.width * 2, opened.height);
  });
  after(async () => {
    // The tests after this one see the app as it was.
    await scale('100');
    await browser.setWindowSize(opened.width, opened.height);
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
