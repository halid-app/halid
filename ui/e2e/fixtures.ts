// The start is a fixture with a timeout of its own: a hook's time would count against the test's.
import { expect, test as base, type Page, type Route } from '@playwright/test';

export { expect };

/** Once the page has drawn what came before. */
export const nextFrame = (page: Page) =>
  page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));

/** A spec or a `describe` sets another with `test.use({ start })`. */
export interface Start {
  /** The page, with the mock's options: `/?fresh`, `/?glanceMs=60`, `/?rolls=500`. */
  url: string;
  shows: string;
  /** The stock photos, which come over the network (picsum.photos): blank ones, or none that ever arrive. */
  photos: keyof typeof PHOTOS;
}

export const LIBRARY: Start = { url: '/', shows: 'text=CineStill 400D · Sep 2026', photos: 'blank' };

/** How long the app has to start: the mock reads every scan's files, slow on a CI runner. */
const START = 60_000;

const PHOTOS = {
  blank: (r: Route) =>
    r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="3" height="2"/>' }),
  // A picture that arrives redraws its frame: nothing waits on it here.
  never: () => {},
};

export const test = base.extend<{ start: Start; app: void }>({
  start: [LIBRARY, { option: true }],
  app: [
    async ({ page, start }, use) => {
      const errors: string[] = [];
      page.on('pageerror', (e) => errors.push(e.message));
      // React's warnings too: a row key two rows share, say.
      page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
      await page.route('https://picsum.photos/**', PHOTOS[start.photos]);
      await page.goto(start.url);
      await expect(page.locator(start.shows).first()).toBeVisible({ timeout: START });
      await use();
      expect(errors, 'runtime and console errors').toEqual([]);
    },
    { auto: true, timeout: START },
  ],
});
