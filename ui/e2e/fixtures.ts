// The app started on the mock backend, for every spec: the stock photos
// answered, the page opened, and the test begun once what the URL opens
// shows. The start is a fixture with a timeout of its own, so a slow runner's
// start neither fails at expect's 5 s nor counts against the test's 30 s, as
// a hook's time would (#401). Any runtime or console error fails the test.
import { expect, test as base, type Route } from '@playwright/test';

export { expect };

/** How the app starts. A spec or a `describe` sets another with `test.use({ start })`. */
export interface Start {
  /** The page, with the mock's options: `/?fresh`, `/?glanceMs=60`, `/?rolls=500`. */
  url: string;
  /** A selector for what shows once the app is up. */
  shows: string;
  /** The stock photos, which come over the network (picsum.photos): blank ones, or none that ever arrive. */
  photos: keyof typeof PHOTOS;
}

/** The library, as the mock's sample starts. */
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
