// The WebDriver the real-app tests drive the app through. macOS's WKWebView
// has no driver of its own, so the `e2e` build embeds one, and Linux uses it
// too. Windows uses WebView2's own (msedgedriver, through tauri-driver): the
// embedded one doesn't build there.
export const DRIVER: 'embedded' | 'external' = process.platform === 'win32' ? 'external' : 'embedded';
