// The UI's scale on the real app (NFR-ACC-01): Preferences' 200% is the
// webview's zoom, so the page has twice the pixel ratio and about half the
// CSS width. Edit's 100% divides by that ratio (domain/zoom.ts), so it stays
// one image pixel per screen pixel at every scale.
import { browser, expect } from '@wdio/globals';
import { dispatch } from './app';

const page = () => browser.execute(() => ({ width: innerWidth, ratio: devicePixelRatio }));

const scale = (value: '100' | '200') =>
  dispatch({ type: 'setPreference', control: 'uiScale', op: { type: 'set', value } });

describe('the UI scale', () => {
  after(async () => {
    // The tests after this one see the app as it was.
    await scale('100');
  });

  it('at 200%, the pixel ratio is twice and the page about half as wide', async () => {
    const at100 = await page();
    await scale('200');
    await browser.waitUntil(async () => (await page()).ratio > at100.ratio * 1.5, {
      timeoutMsg: 'the pixel ratio never changed',
    });
    const at200 = await page();
    expect(at200.ratio).toBeCloseTo(at100.ratio * 2, 1);
    // Half, or a little more: the window grows to its new minimum, as far as the screen allows.
    expect(at200.width).toBeGreaterThanOrEqual(at100.width / 2 - 1);
    expect(at200.width).toBeLessThan(at100.width * 0.6);
    await scale('100');
    await browser.waitUntil(async () => (await page()).ratio < at100.ratio * 1.1, { timeoutMsg: 'it never came back' });
    expect((await page()).ratio).toBeCloseTo(at100.ratio, 2);
    // The window keeps the size it has.
    expect((await page()).width).toBeGreaterThanOrEqual(at100.width);
  });
});
