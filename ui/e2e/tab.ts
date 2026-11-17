// Tab as the app's webviews have it: to every control, buttons included.
// The Mac app's WKWebView does (wry sets WKPreferences.tabFocusesLinks), and
// so do WebKitGTK and Chromium. Playwright's WebKit on macOS follows the
// system's Keyboard navigation setting instead, off by default, which leaves
// buttons to Option-Tab.
import type { Page } from '@playwright/test';

const KEY = (page: Page) =>
  page.context().browser()?.browserType().name() === 'webkit' && process.platform === 'darwin' ? 'Alt+Tab' : 'Tab';

/** Press Tab, as the app's webview takes it. */
export const tab = (page: Page) => page.keyboard.press(KEY(page));
