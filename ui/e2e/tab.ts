// The app's webviews Tab to every control; Playwright's WebKit on macOS does so only with Alt.
// That is the app's Tab on pages only: Radix's focus trap and Halid's own Tab keys (controls, modes, pickers)
// ignore ⌥Tab, so Tab in a dialog or through those is tested in Chrome.
import type { Page } from '@playwright/test';

const KEY = (page: Page) =>
  page.context().browser()?.browserType().name() === 'webkit' && process.platform === 'darwin' ? 'Alt+Tab' : 'Tab';

export const tab = (page: Page) => page.keyboard.press(KEY(page));

export const shiftTab = (page: Page) => page.keyboard.press(`Shift+${KEY(page)}`);
