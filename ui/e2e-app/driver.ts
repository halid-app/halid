// The WebDriver the real-app tests drive the app through. macOS's WKWebView
// has no driver of its own, so the `e2e` build embeds one, and Linux uses it
// too. Windows uses WebView2's own (msedgedriver, through tauri-driver): the
// embedded one doesn't build there.
import { execFileSync } from 'node:child_process';
import net from 'node:net';

export const DRIVER: 'embedded' | 'external' = process.platform === 'win32' ? 'external' : 'embedded';

/** The embedded driver's port, which the service is given too: `TAURI_WEBDRIVER_PORT`, else 4445. */
export const PORT = Number(process.env.TAURI_WEBDRIVER_PORT ?? 4445);

/**
 * What answers on `port` on this machine, by process ID and command line,
 * or `null` when nothing does. The service takes whatever answers on its
 * port for the app it started, so another checkout's test app there would
 * get a run's commands.
 */
export async function portHolder(port: number): Promise<string | null> {
  const taken = await new Promise<boolean>((resolve) => {
    const socket = net.connect(port, '127.0.0.1');
    socket.once('connect', () => {
      socket.destroy();
      resolve(true);
    });
    socket.once('error', () => resolve(false));
  });
  if (!taken) return null;
  try {
    const pids = execFileSync('lsof', ['-t', '-nP', `-iTCP:${port}`, '-sTCP:LISTEN'], { encoding: 'utf8' });
    const list = pids.trim().split('\n').join(',');
    return execFileSync('ps', ['-o', 'pid=,command=', '-p', list], { encoding: 'utf8' }).trim();
  } catch {
    return 'a process lsof can’t name';
  }
}

/**
 * The app's arguments. In the background, macOS naps an app: its timers
 * are put off, and its threads run at background priority, three or four
 * times slower. The tests' window is rarely in front, so the app
 * runs as if it were (`NSAppSleepDisabled`, read from its arguments).
 */
export const APP_ARGS = process.platform === 'darwin' ? ['-NSAppSleepDisabled', 'YES'] : [];
