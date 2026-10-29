// The WebDriver the real-app tests drive the app through. macOS's WKWebView
// has no driver of its own, so the `e2e` build embeds one, and Linux uses it
// too. Windows uses WebView2's own (msedgedriver, through tauri-driver): the
// embedded one doesn't build there.
export const DRIVER: 'embedded' | 'external' = process.platform === 'win32' ? 'external' : 'embedded';

/**
 * The app's arguments. In the background, macOS naps an app: its timers
 * are put off, and its threads run at background priority, three or four
 * times slower (#84). The tests' window is rarely in front, so the app
 * runs as if it were (`NSAppSleepDisabled`, read from its arguments).
 */
export const APP_ARGS = process.platform === 'darwin' ? ['-NSAppSleepDisabled', 'YES'] : [];
