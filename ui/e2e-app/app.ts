// What the real-app tests do to the app, and read back from its files.
import { browser } from '@wdio/globals';
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import type {
  BaseSettings,
  Command,
  ExportPlan,
  FrameEdit,
  ImportTarget,
  LevelsSettings,
  Pick,
  Reply,
  RollId,
  ScanId,
} from '../src/backend/contract.gen';
import { APP_ARGS, DRIVER } from './driver';
import { slow } from './slow';

const fixture = () => process.env.FC_E2E_FIXTURE!;

export async function dispatch(command: Command): Promise<Reply> {
  const response = await browser.execute((c) => window.__TAURI_INTERNALS__.invoke('dispatch', { command: c }), command);
  const r = response as { outcome: { status: string; value: Reply } };
  if (r.outcome.status !== 'ok') throw new Error(`refused: ${JSON.stringify(r.outcome.value)}`);
  return r.outcome.value;
}

/** Straight to the engine, as WebDriver can't drive the folder picker; `shot` sets where it sorts. */
export async function importRoll(name: string, shot: string) {
  const imported = await importCopy(name, {
    type: 'newRoll',
    meta: { id: '', name, stock: null, format: '35mm', shot: { start: shot }, camera: '', lens: '', notes: '' },
  });
  await toLibrary();
  await browser.waitUntil(async () => (await text('[data-component="LibraryRollRow"]')).includes(name));
  return imported;
}

/** Another copy, imported as a new scan of `roll` (FR-VER-01). */
export async function importScan(roll: RollId, name: string) {
  return (await importCopy(name, { type: 'existingRoll', roll })).folder;
}

/** Once its analysis is in: on a slow runner it runs past the reply, and a test would race it. */
async function importCopy(name: string, target: ImportTarget) {
  const folder = path.join(fixture(), '..', 'scans', name);
  fs.cpSync(path.join(fixture(), 'c41-bayer', 'roll'), folder, { recursive: true });
  const flat = path.join(fixture(), 'c41-bayer', 'flat.dng');
  const reply = await dispatch({
    type: 'importScan',
    path: folder,
    target,
    setup: { name: 'e2e', flat, mirrored: null },
    recipe: null,
    scanDate: null,
    settings: null,
  });
  if (reply.type !== 'imported') throw new Error(`not imported: ${JSON.stringify(reply)}`);
  await waitForAnalysis(folder);
  return { folder, roll: reply.roll, scan: reply.scan };
}

/** Base and levels come last, after every frame's detection (§9.4), so the corners are in too. */
async function waitForAnalysis(folder: string) {
  await waitForDisk(
    () => {
      const v = savedVariant(folder);
      return !!v?.base.rgb && !!v.levels.roll;
    },
    `the analysis of ${path.basename(folder)}`,
    5 * 60_000,
  );
}

/** In Review: an accept waits for the frames on show to have converted (§5.3). */
export async function waitForConverted() {
  await browser.waitUntil(async () => !(await browser.$('[data-component="Converting"]').isExisting()), {
    timeout: slow(60_000),
    timeoutMsg: 'the frames on show never converted',
  });
}

/** A roll found blank in every frame (FR-LAB-19) never gets levels: that fails at once. */
export async function waitForExportable(scan: ScanId, timeout = slow(60_000)) {
  let plan: ExportPlan | undefined;
  await browser.waitUntil(
    async () => {
      const r = await dispatch({ type: 'planExport', scan, variant: 'default', scope: { type: 'roll' } });
      plan = r.type === 'exportPlan' ? r.plan : undefined;
      // No frame is skipped before the analysis has looked.
      const allSkipped = !!plan && plan.accepted.length + plan.corrected.length + plan.auto.length === 0;
      return !!plan && (plan.blocked === null || allSkipped);
    },
    { timeout, interval: 250, timeoutMsg: 'the roll was never analysed' },
  );
  if (plan?.blocked)
    throw new Error(
      `the analysis found every frame blank, so the roll has no levels to export with: ` +
        `for a perf run, FC_PERF_RAW must be a frame with a picture, from mid-roll, not the leader or a blank`,
    );
}

/** As the webview reports a drop: WebDriver can't drive the native folder picker (FR-IMP-01). */
export async function dropFolder(folder: string) {
  await browser.execute(
    (p) =>
      window.__TAURI_INTERNALS__.invoke('plugin:event|emit', {
        event: 'tauri://drag-drop',
        payload: { paths: [p], position: { x: 0, y: 0 } },
      }),
    folder,
  );
}

/** The library, with its first roll selected. */
export async function toLibrary() {
  await press('Ctrl+KeyL');
  await browser.$('[data-component="LibraryRollRow"]').waitForExist();
  await press('KeyG', 'KeyG');
}

const NAMED: Record<string, string> = { Equal: '=', Space: ' ' };

/** By physical code ("KeyQ", "Shift+Enter"): drivers' own key actions get punctuation's code wrong. */
export async function press(...combos: string[]) {
  for (const combo of combos) {
    const parts = combo.split('+');
    const code = parts.pop()!;
    const shift = parts.includes('Shift');
    const ctrl = parts.includes('Ctrl');
    const alt = parts.includes('Alt');
    const letter = /^Key([A-Z])$/.exec(code)?.[1];
    const key = letter ? (shift ? letter : letter.toLowerCase()) : (NAMED[code] ?? code);
    await browser.execute(
      (key, code, shiftKey, ctrlKey, altKey) => {
        const target = document.activeElement ?? document.body;
        const init = { key, code, shiftKey, ctrlKey, altKey, bubbles: true, cancelable: true };
        const button = target instanceof HTMLButtonElement && !ctrlKey ? target : null;
        const down = new KeyboardEvent('keydown', init);
        target.dispatchEvent(down);
        if (button && key === 'Enter' && !down.defaultPrevented) button.click();
        target.dispatchEvent(new KeyboardEvent('keyup', init));
        if (button && key === ' ' && !down.defaultPrevented) button.click();
      },
      key,
      code,
      shift,
      ctrl,
      alt,
    );
  }
}

/** The frames Edit's light table shows, whichever draws them: the CPU's tiles or the GPU's canvas. */
export async function shownInEdit(): Promise<string[]> {
  return browser.execute(() => {
    const table = document.querySelector('[data-component="LightTable"]');
    const tiles = [...(table?.querySelectorAll('img') ?? [])].map((im) => /\/(f\d+)\?/.exec(im.src)?.[1]);
    const gpu = table?.querySelector<HTMLCanvasElement>('canvas[data-component="GpuFrame"]')?.dataset.frame;
    return [...tiles, gpu].filter((f): f is string => !!f);
  });
}

/** Until Edit's frame shows a newer revision on top: at `full` detail, or at all (`first`, a tile); NaN after 10 s. */
export const timedInEdit = (steps: readonly string[], mode: 'gpu' | 'cpu', until: 'first' | 'full' = 'full') =>
  browser.executeAsync(
    (steps: string[], mode: string, until: string, done: (ms: number) => void) => {
      // Newer than any on show: closing a mode redraws the frame before first.
      const table = document.querySelector('[data-component="LightTable"]')!;
      const revOf = (src: string) => Number(/[?&]rev=(\d+)/.exec(src)?.[1] ?? -1);
      const imgs = (selector: string) => [...table.querySelectorAll<HTMLImageElement>(selector)];
      const all = () => imgs('img').filter((im) => /\/(preview|region)\//.test(im.src));
      const before = Math.max(-1, ...all().map((im) => revOf(im.src)));
      const fresh = (im: HTMLImageElement) => revOf(im.src) > before && im.complete && im.naturalWidth > 0;
      // On top: full-resolution tiles, else the frame at its own size, else the detail over its tile.
      const shown = () => {
        const tiles = imgs('[data-role="full-res"] img');
        const top = tiles.length ? tiles : imgs('[data-role="own-size"] img');
        if (top.length) return top.every(fresh);
        const frame = all().filter((im) => im.src.includes('/preview/') && !im.src.includes('view='));
        return frame.some((im) => fresh(im) && (until === 'first' || im.src.includes('size=detail')));
      };
      // Crop mode isn't the GPU's: the canvas is back on the page by the draw.
      const drawnRev = window.halidGpu.drawnRev();
      const drawn =
        mode === 'gpu'
          ? new Promise<void>((resolve) => {
              const on = (e: Event) => {
                if ((e as CustomEvent<{ rev: number }>).detail.rev <= drawnRev) return;
                document.removeEventListener('fc-drawn', on);
                resolve();
              };
              document.addEventListener('fc-drawn', on);
            })
          : null;
      const t = performance.now();
      for (const step of steps) {
        const target = document.activeElement ?? document.body;
        if (step === 'paste') {
          target.dispatchEvent(new Event('paste', { bubbles: true, cancelable: true }));
          continue;
        }
        const parts = step.split('+');
        const code = parts.pop()!;
        const letter = /^Key([A-Z])$/.exec(code)?.[1];
        const init = {
          key: letter ? letter.toLowerCase() : code === 'Space' ? ' ' : code,
          code,
          shiftKey: parts.includes('Shift'),
          altKey: parts.includes('Alt'),
          ctrlKey: parts.includes('Ctrl'),
          bubbles: true,
          cancelable: true,
        };
        for (const type of ['keydown', 'keyup']) target.dispatchEvent(new KeyboardEvent(type, init));
      }
      // A key that changed nothing fails the run, not hangs it.
      const timer = setTimeout(() => done(NaN), 10_000);
      const end = () => {
        clearTimeout(timer);
        done(performance.now() - t);
      };
      if (drawn) void drawn.then(end);
      else {
        // Events, not a timer: a window that isn't in front gets its timers slowed.
        const check = () => {
          if (!shown()) return;
          observer.disconnect();
          table.removeEventListener('load', check, true);
          end();
        };
        const observer = new MutationObserver(check);
        observer.observe(table, { subtree: true, childList: true, attributes: true, attributeFilter: ['src'] });
        table.addEventListener('load', check, true);
        check();
      }
    },
    [...steps],
    mode,
    until,
  );

/** Kill the app at once, as a crash would, with no chance to save; killed, it leaves macOS no crash to reopen it from. */
export async function crash() {
  const pid = (await browser.execute(() => window.__TAURI_INTERNALS__.invoke('e2e_pid'))) as number;
  process.kill(pid, 'SIGKILL');
  // Before a new one starts: this one's port and library lock go with it.
  await browser.waitUntil(() => !running(pid), { timeout: 10_000, timeoutMsg: 'the app never died' });
}

function running(pid: number) {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

/** The test starts it, as the embedded driver is the app's; resolves to when, in `Date.now()` time. */
export async function relaunch() {
  const started = Date.now();
  if (DRIVER === 'embedded') {
    const port = browser.options.port ?? 4445;
    const app = spawn(process.env.FC_E2E_APP!, APP_ARGS, {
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
  }
  await browser.reloadSession();
  return started;
}

/** Retried: Windows won't move a folder with a file open, and the app reads RAWs after a change. */
export async function moveFolder(from: string, to: string) {
  const start = Date.now();
  for (;;) {
    try {
      fs.renameSync(from, to);
      return;
    } catch (e) {
      const code = (e as NodeJS.ErrnoException).code;
      if ((code !== 'EPERM' && code !== 'EBUSY') || Date.now() - start > 30_000) throw e;
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
}

/** Type into the focused text field, as a user's typing changes it. */
export async function typeText(text: string) {
  await browser.execute((t) => {
    const input = document.activeElement as HTMLInputElement;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(input, t);
    input.dispatchEvent(new Event('input', { bubbles: true }));
  }, text);
}

/** The clipboard's Copy or Paste, as the menu (or Ctrl C, Ctrl V) sends it to the page. */
export async function clipboard(type: 'copy' | 'paste') {
  await browser.execute((t) => {
    (document.activeElement ?? document.body).dispatchEvent(new Event(t, { bubbles: true, cancelable: true }));
  }, type);
}

/** The text of an element, once it exists. */
export const text = async (selector: string) => (await browser.$(selector)).getText();

interface VariantFile {
  variant: { id: string; name: string };
  base: BaseSettings;
  levels: LevelsSettings;
  frames: Record<string, FrameEdit>;
  strip: { activeFrame: number };
}

/** A scan's `default` variant as saved in its folder (SPEC §9.6). */
export function savedVariant(folder: string): VariantFile | null {
  try {
    return JSON.parse(fs.readFileSync(path.join(folder, '.halid', 'variants', 'default.json'), 'utf8')) as VariantFile;
  } catch {
    return null;
  }
}

/** Every variant of a scan as saved in its folder, by name. */
export function savedVariants(folder: string): Record<string, VariantFile> {
  const dir = path.join(folder, '.halid', 'variants');
  const files = fs.existsSync(dir) ? fs.readdirSync(dir).filter((f) => f.endsWith('.json')) : [];
  const variants = files.map((f) => JSON.parse(fs.readFileSync(path.join(dir, f), 'utf8')) as VariantFile);
  return Object.fromEntries(variants.map((v) => [v.variant.name, v]));
}

interface SavedRoll {
  id: RollId;
  name: string;
  scans: { id: string; path: string }[];
  pick?: Pick;
}

/** A roll as the library saved it, by name (SPEC §9.6), or `undefined` once it's removed. */
export function savedRoll(name: string): SavedRoll | undefined {
  try {
    const library = JSON.parse(fs.readFileSync(path.join(process.env.HALID_DIR!, 'data', 'library.json'), 'utf8')) as {
      rolls: SavedRoll[];
    };
    return library.rolls.find((r) => r.name === name);
  } catch {
    return undefined;
  }
}

/** The app's log (FR-HELP-04), as it is on disk now: empty before there is one. */
export function logText(): string {
  try {
    return fs.readFileSync(path.join(process.env.HALID_DIR!, 'logs', 'halid.log'), 'utf8');
  } catch {
    return '';
  }
}

/** Wait until `ok` holds of what's on disk, re-reading it every poll. */
export async function waitForDisk(ok: () => boolean, what: string, timeout = slow(10_000)) {
  await browser.waitUntil(
    async () => {
      try {
        return ok();
      } catch {
        return false;
      }
    },
    { timeout, timeoutMsg: `${what} was never saved` },
  );
}

/** Wait until the saved variant passes `ok`: autosave writes 500 ms after the last change (FR-DATA-03). */
export async function waitForSave(folder: string, ok: (v: VariantFile) => boolean) {
  await browser.waitUntil(
    () => {
      const v = savedVariant(folder);
      return !!v && ok(v);
    },
    { timeout: slow(10_000), timeoutMsg: `the variant in ${folder} was never saved as expected` },
  );
  return savedVariant(folder)!;
}

/** A frame's state and Lab steps, for comparing with what's expected. */
export const brief = (f: FrameEdit) => ({ state: f.state, ...f.lab });

export function percentile(values: number[], p: number) {
  const v = [...values].sort((a, b) => a - b);
  return v[Math.round((p / 100) * (v.length - 1))];
}

/** What a TIFF file says about itself: its size, samples and bits, and its ICC profile's length. */
export function tiffInfo(file: string) {
  const b = fs.readFileSync(file);
  if (b.toString('latin1', 0, 2) !== 'II' || b.readUInt16LE(2) !== 42)
    throw new Error(`${file} isn't a little-endian TIFF`);
  const ifd = b.readUInt32LE(4);
  const tags = new Map<number, { type: number; count: number; at: number }>();
  for (let i = 0; i < b.readUInt16LE(ifd); i++) {
    const e = ifd + 2 + i * 12;
    tags.set(b.readUInt16LE(e), { type: b.readUInt16LE(e + 2), count: b.readUInt32LE(e + 4), at: e + 8 });
  }
  /** A tag's first value: a SHORT or a LONG, in the entry or where it points. */
  const first = (tag: number) => {
    const t = tags.get(tag);
    if (!t) return undefined;
    const size = t.type === 3 ? 2 : 4;
    const at = t.count * size > 4 ? b.readUInt32LE(t.at) : t.at;
    return size === 2 ? b.readUInt16LE(at) : b.readUInt32LE(at);
  };
  return {
    width: first(256),
    height: first(257),
    bits: first(258),
    samples: first(277),
    icc: tags.get(34675)?.count ?? 0,
    bytes: b.length,
  };
}
