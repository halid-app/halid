// NFR-PERF-08 on the real app: a library of 500 rolls opens in under a
// second and scrolls at 60 fps in both views. Report-only, like the
// benchmarks: the numbers go in docs/performance.md.
import { browser, expect } from '@wdio/globals';
import { crash, percentile, press, relaunch } from './app';

/** Every thumbnail on screen in the library has loaded. */
const firstScreen = () =>
  browser.execute(() => {
    const list = document.querySelector('[data-scroller="lib"]');
    if (!list) return false;
    const view = list.getBoundingClientRect();
    const shown = [...list.querySelectorAll<HTMLImageElement>('[data-component="Frame"] img')].filter((im) => {
      const r = im.getBoundingClientRect();
      return r.bottom > view.top && r.top < view.bottom && r.right > view.left && r.left < view.right;
    });
    return shown.length > 0 && shown.every((im) => im.complete && im.naturalWidth > 0);
  });

/**
 * Scroll the library `px` pixels a frame for `frames` frames, from the top,
 * and time each frame: what a steady scroll (or a fling) looks like.
 */
const scroll = (px: number, frames: number) =>
  browser.executeAsync(
    (px: number, frames: number, done: (times: number[]) => void) => {
      const list = document.querySelector<HTMLElement>('[data-scroller="lib"]')!;
      list.scrollTop = 0;
      const times: number[] = [];
      const step = (t: number) => {
        times.push(t);
        list.scrollTop += px;
        if (times.length < frames) requestAnimationFrame(step);
        else done(times);
      };
      // Settle first.
      setTimeout(() => requestAnimationFrame(step), 300);
    },
    px,
    frames,
  );

function report(name: string, times: number[]) {
  const gaps = times.slice(1).map((t, i) => t - times[i]);
  const fps = (gaps.length * 1000) / (times[times.length - 1] - times[0]);
  // A frame late by half a refresh or more is a dropped frame.
  const refresh = percentile(gaps, 50);
  const dropped = gaps.filter((g) => g > refresh * 1.5).length;
  console.log(
    `${name}: ${fps.toFixed(1)} fps, frame p50 ${refresh.toFixed(1)} ms, p95 ${percentile(gaps, 95).toFixed(1)} ms, max ${Math.max(...gaps).toFixed(1)} ms, ${dropped} of ${gaps.length} dropped`,
  );
  return { fps, dropped: dropped / gaps.length };
}

describe('a 500-roll library (NFR-PERF-08)', function () {
  this.timeout(10 * 60_000);

  before(async () => {
    await expect(browser.$('[data-component="TopBar"]')).toHaveText(expect.stringContaining('500 rolls'));
  });

  it('opens on its first screen of thumbnails', async () => {
    const times: number[] = [];
    for (let run = 0; run < 3; run++) {
      await crash();
      const started = await relaunch();
      await browser.waitUntil(firstScreen, { interval: 10, timeout: 30_000, timeoutMsg: 'the library never showed' });
      times.push(Date.now() - started);
    }
    // The first start reads the files cold; the rest from the OS's cache.
    console.log(`open, launch to first screen: ${times.map((t) => `${t} ms`).join(', ')}`);
    expect(Math.min(...times)).toBeGreaterThan(0);
  });

  for (const view of ['strips', 'sleeves'] as const) {
    it(`scrolls the ${view} view`, async () => {
      if (view === 'sleeves') await press('KeyV');
      const steady = report(`${view}, 30 px a frame`, await scroll(30, 600));
      const fling = report(`${view}, 150 px a frame`, await scroll(150, 300));
      expect(steady.fps).toBeGreaterThan(0);
      expect(fling.fps).toBeGreaterThan(0);
    });
  }
});
