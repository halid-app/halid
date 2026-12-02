// The `e2e` build embeds a WebDriver, as WKWebView has none; Windows uses msedgedriver.
import { execFileSync } from 'node:child_process';
import net from 'node:net';

export const DRIVER: 'embedded' | 'external' = process.platform === 'win32' ? 'external' : 'embedded';

/** The embedded driver's port, which the service is given too: `TAURI_WEBDRIVER_PORT`, else 4445. */
export const PORT = Number(process.env.TAURI_WEBDRIVER_PORT ?? 4445);

/** The service takes whatever answers on its port, so another checkout's app would get our commands. */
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

/** No App Nap, three or four times slower: the tests' window is rarely in front. */
export const APP_ARGS = process.platform === 'darwin' ? ['-NSAppSleepDisabled', 'YES'] : [];
