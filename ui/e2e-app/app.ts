// What the real-app tests do to the app, and read back from its files.
import { browser } from '@wdio/globals';
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import type { Command, FrameEdit, ImportTarget, Reply } from '../src/backend/contract.gen';

const fixture = () => process.env.FC_E2E_FIXTURE!;

/** Send one command to the engine, as the UI does (SPEC §9.3). */
export async function dispatch(command: Command): Promise<Reply> {
  const response = await browser.execute(
    (c) =>
      (
        window as unknown as { __TAURI_INTERNALS__: { invoke(cmd: string, args: unknown): Promise<unknown> } }
      ).__TAURI_INTERNALS__.invoke('dispatch', { command: c }),
    command,
  );
  const r = response as { outcome: { status: string; value: Reply } };
  if (r.outcome.status !== 'ok') throw new Error(`refused: ${JSON.stringify(r.outcome.value)}`);
  return r.outcome.value;
}

/**
 * A copy of the fixture's 36-frame roll, imported as a new roll with its
 * flat-field, and selected in the library: shot on `shot`, so it sorts first
 * when it's the latest. WebDriver can't drive the native folder picker, so
 * this is the one step that goes straight to the engine.
 */
export async function importRoll(name: string, shot: string): Promise<string> {
  const folder = path.join(fixture(), '..', 'scans', name);
  fs.cpSync(path.join(fixture(), 'c41-bayer', 'roll'), folder, { recursive: true });
  const target: ImportTarget = {
    type: 'newRoll',
    meta: { id: '', name, stock: null, format: '35mm', shot: { start: shot }, camera: '', lens: '', notes: '' },
  };
  const flat = path.join(fixture(), 'c41-bayer', 'flat.dng');
  await dispatch({ type: 'importScan', path: folder, target, setup: { name: 'e2e', flat }, scanDate: null });
  await toLibrary();
  await browser.waitUntil(async () => (await text('[data-component="LibraryRollRow"]')).includes(name));
  return folder;
}

/** The library, with its first roll selected. */
export async function toLibrary() {
  await press('Ctrl+KeyL');
  await browser.$('[data-component="LibraryRollRow"]').waitForExist();
  await press('KeyG', 'KeyG');
}

const NAMED: Record<string, string> = { Equal: '=' };

/**
 * Press keys by physical code, e.g. "KeyQ", "Shift+Enter", "Ctrl+Shift+KeyZ".
 *
 * The embedded WebDriver sends key events from JavaScript too, but gives
 * punctuation the key as its `code` ("=" for Equal), and the app matches
 * codes (FR-KEY-01). So the tests send the same events, with the right code.
 */
export async function press(...combos: string[]) {
  for (const combo of combos) {
    const parts = combo.split('+');
    const code = parts.pop()!;
    const shift = parts.includes('Shift');
    const ctrl = parts.includes('Ctrl');
    const letter = /^Key([A-Z])$/.exec(code)?.[1];
    const key = letter ? (shift ? letter : letter.toLowerCase()) : (NAMED[code] ?? code);
    await browser.execute(
      (key, code, shiftKey, ctrlKey) => {
        const target = document.activeElement ?? document.body;
        for (const type of ['keydown', 'keyup'])
          target.dispatchEvent(
            new KeyboardEvent(type, { key, code, shiftKey, ctrlKey, bubbles: true, cancelable: true }),
          );
      },
      key,
      code,
      shift,
      ctrl,
    );
  }
}

/** Kill the app at once, as a crash would, with no chance to save (an `e2e` build's command). */
export async function crash() {
  await browser
    .execute(() =>
      (
        window as unknown as { __TAURI_INTERNALS__: { invoke(cmd: string): Promise<unknown> } }
      ).__TAURI_INTERNALS__.invoke('e2e_crash'),
    )
    .catch(() => undefined);
}

/**
 * Start the app again after a crash, on the same library and WebDriver
 * port, and move the session over to it. (The service started the first
 * one; this one lives until the test's worker exits.)
 */
export async function relaunch() {
  const port = browser.options.port ?? 4445;
  const app = spawn(process.env.FC_E2E_APP!, [], {
    env: { ...process.env, TAURI_WEBDRIVER_PORT: String(port), WDIO_EMBEDDED_SERVER: 'true' },
    stdio: 'ignore',
  });
  process.once('exit', () => app.kill());
  await browser.waitUntil(
    async () => {
      try {
        return (await fetch(`http://127.0.0.1:${port}/status`)).ok;
      } catch {
        return false;
      }
    },
    { timeout: 60_000, timeoutMsg: 'the app never came back' },
  );
  await browser.reloadSession();
}

/** The text of an element, once it exists. */
export const text = async (selector: string) => (await browser.$(selector)).getText();

interface VariantFile {
  frames: Record<string, FrameEdit>;
  strip: { activeFrame: number };
}

/** A scan's `default` variant as saved in its folder (SPEC §9.6). */
export function savedVariant(folder: string): VariantFile | null {
  try {
    return JSON.parse(
      fs.readFileSync(path.join(folder, '.filmconv', 'variants', 'default.json'), 'utf8'),
    ) as VariantFile;
  } catch {
    return null;
  }
}

/** Wait until the saved variant passes `ok`: autosave writes 500 ms after the last change (FR-DATA-03). */
export async function waitForSave(folder: string, ok: (v: VariantFile) => boolean) {
  await browser.waitUntil(
    () => {
      const v = savedVariant(folder);
      return !!v && ok(v);
    },
    { timeout: 10_000, timeoutMsg: `the variant in ${folder} was never saved as expected` },
  );
  return savedVariant(folder)!;
}

/** A frame's state and Lab steps, for comparing with what's expected. */
export const brief = (f: FrameEdit) => ({ state: f.state, ...f.lab });

/** The p-th percentile of some timings. */
export function percentile(values: number[], p: number) {
  const v = [...values].sort((a, b) => a - b);
  return v[Math.round((p / 100) * (v.length - 1))];
}
