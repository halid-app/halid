// The README's screenshots and its walkthrough loop, taken from the real app
// on real negatives. The photos aren't in the repository: readme.shoot.json
// names the rolls (folders under HALID_SHOTS_PHOTOS), how each frame is
// turned, and what each shot shows. Each roll is imported from a copy, since
// import writes into its folder. scripts/readme-media.mjs frames the shots.
import { browser } from '@wdio/globals';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import type { Stock } from '../src/backend/contract.gen';
import { dispatch, press, savedVariant, waitForDisk } from './app';

interface Roll {
  /** Under HALID_SHOTS_PHOTOS. */
  folder: string;
  name: string;
  /** A catalogue stock's id. */
  stock: string;
  /** Frames left out of the copy: people who didn't ask to be in a README. */
  leaveOut?: string[];
  /** Quarter turns clockwise, by RAW file; 3 is one anticlockwise. */
  turns?: Record<string, number>;
}

interface Step {
  /** Key codes, as `press` takes them. */
  keys: string[];
  /** The keys as the loop shows them. */
  label?: string;
  caption: string;
  /** How long the loop holds the frame, in ms. */
  hold: number;
}

interface Still {
  name: string;
  /** Its width in the README, in pixels at 2×. */
  width: number;
  view: 'library' | 'review' | 'edit';
  roll?: string;
  frame?: string;
  /** Review: the strip at the top. */
  strip?: number;
  keys?: string[];
  /** The window's size for it, CSS pixels, when not the app's own. */
  window?: [number, number];
}

interface Shoot {
  setup: { name: string; mirrored: boolean };
  rolls: Roll[];
  loop: { name: string; width: number; roll: string; frame: string; steps: Step[] };
  stills: Still[];
}

const shoot = JSON.parse(
  fs.readFileSync(process.env.HALID_SHOTS ?? path.join(import.meta.dirname, 'readme.shoot.json'), 'utf8'),
) as Shoot;
const photos = process.env.HALID_SHOTS_PHOTOS!;
const out = process.env.HALID_SHOTS_OUT ?? path.join(os.tmpdir(), 'halid-readme-shots');
/** The rolls' copies, removed when the shoot is done. */
const work = fs.mkdtempSync(path.join(os.tmpdir(), 'halid-'));

const rawFiles = (folder: string) =>
  fs
    .readdirSync(folder)
    .filter((f) => !f.startsWith('.'))
    .sort();
/** Each roll's copy, and the flat-field the import found in it. */
const copies = new Map<string, { folder: string; flat: string | null }>();
/** A roll's frames in order, by RAW file: the folder's, but its flat-field. */
const framesOf = (roll: string) => {
  const { folder, flat } = copies.get(roll)!;
  return rawFiles(folder).filter((f) => f !== flat);
};

/**
 * Every picture in view done loading (or failed), then a moment for the
 * renders behind them. Pictures out of view load lazily, when scrolled to.
 */
async function settle(ms: number) {
  await browser.waitUntil(
    () =>
      browser.execute(() =>
        [...document.querySelectorAll('img')]
          .filter((i) => {
            const r = i.getBoundingClientRect();
            return r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth;
          })
          .every((i) => i.complete),
      ),
    { timeout: 120_000, interval: 250 },
  );
  await browser.pause(ms);
}

async function capture(name: string) {
  await browser.saveScreenshot(path.join(out, `${name}.png`));
}

/** The library, as Ctrl+L leaves it. */
async function toLibrary() {
  await press('Ctrl+KeyL');
  await browser.waitUntil(async () => (await browser.$('[data-component="LibraryRollRow"]')).isDisplayed());
}

/** Review on `roll`, from the library by keys: its row (gg, then j), then o. */
async function openRoll(roll: string) {
  await toLibrary();
  const rows = await browser.execute(() =>
    [...document.querySelectorAll('[data-component="LibraryRollRow"]')].map((r) => r.textContent ?? ''),
  );
  const at = rows.findIndex((r) => r.includes(roll));
  await press('KeyG', 'KeyG', ...Array<string>(at).fill('KeyJ'), 'KeyO');
  await browser.$('[data-component="ReviewGrid"]').waitForExist();
}

/** The frame showing `file`: frames are numbered in file order (FR-LAB-02). */
async function toFrame(roll: string, file: string) {
  const at = framesOf(roll).indexOf(file);
  if (at < 0) throw new Error(`${file} isn't in ${roll}`);
  await press('Home', ...Array<string>(at).fill('ArrowRight'));
}

describe('the README', function () {
  this.timeout(30 * 60_000);

  before(async () => {
    fs.rmSync(out, { recursive: true, force: true });
    fs.mkdirSync(out, { recursive: true });
    // The window is rarely in front while this runs, and macOS stops an
    // occluded web view's animation frames: Review would never scroll to its
    // active strip. Timers still run (APP_ARGS), so frames come from them.
    await browser.execute(() => {
      window.requestAnimationFrame = (cb) => window.setTimeout(() => cb(performance.now()), 16);
      window.cancelAnimationFrame = (id) => window.clearTimeout(id);
    });
  });

  after(() => fs.rmSync(work, { recursive: true, force: true }));

  it('imports the rolls, turned as the shoot says', async () => {
    const catalog = await dispatch({ type: 'getCatalog' });
    if (catalog.type !== 'catalog') throw new Error(JSON.stringify(catalog));
    const created = await dispatch({ type: 'createSetup', name: shoot.setup.name });
    if (created.type !== 'setup') throw new Error(JSON.stringify(created));
    await dispatch({ type: 'updateSetup', setup: created.setup.id, patch: { mirrored: shoot.setup.mirrored } });

    for (const roll of shoot.rolls) {
      const found = catalog.stocks.find((s) => s.id === roll.stock);
      if (!found) throw new Error(`no stock ${roll.stock}`);
      const stock: Stock = { id: found.id, name: found.name, process: found.process, iso: found.iso };
      // Named after the roll: the export dialog shows the folder.
      const folder = path.join(work, roll.name);
      fs.mkdirSync(folder);
      for (const f of rawFiles(path.join(photos, roll.folder)).filter((f) => !roll.leaveOut?.includes(f)))
        fs.copyFileSync(path.join(photos, roll.folder, f), path.join(folder, f), fs.constants.COPYFILE_FICLONE);
      // The flat-field the import offers (FR-IMP-06): the evenest capture in the folder.
      const listed = await dispatch({ type: 'scanFolder', path: folder });
      if (listed.type !== 'folder') throw new Error(JSON.stringify(listed));
      const flat = listed.listing.flatField ?? null;
      copies.set(roll.name, { folder, flat });

      const reply = await dispatch({
        type: 'importScan',
        path: folder,
        target: {
          type: 'newRoll',
          meta: { id: '', name: roll.name, stock, format: '35mm', shot: {}, camera: '', lens: '', notes: '' },
        },
        setup: { name: shoot.setup.name, flat: flat && path.join(folder, flat) },
        recipe: null,
        scanDate: null,
        startOver: false,
      });
      if (reply.type !== 'imported') throw new Error(JSON.stringify(reply));
      await waitForDisk(() => !!savedVariant(folder)?.levels.roll, `the analysis of ${roll.name}`, 10 * 60_000);

      // Turned in Edit, frame by frame, as the operator would.
      await openRoll(roll.name);
      await press('KeyZ');
      await browser.$('[data-component="LightTable"]').waitForExist();
      await press('Home');
      for (const f of framesOf(roll.name)) {
        const turns = roll.turns?.[f] ?? 0;
        await press(...(turns === 3 ? ['BracketLeft'] : Array<string>(turns).fill('BracketRight')));
        await press('ArrowRight');
      }
      await press('KeyZ');
    }
  });

  it('plays the walkthrough', async () => {
    const { loop } = shoot;
    await openRoll(loop.roll);
    await toFrame(loop.roll, loop.frame);
    const frames = [];
    for (const [i, step] of loop.steps.entries()) {
      // The last step's toast gone first: it would sit on the next view.
      await browser
        .waitUntil(async () => !(await (await browser.$('[data-component="Toast"]')).isDisplayed()), { timeout: 5000 })
        .catch(() => undefined);
      await press(...step.keys);
      await settle(i === 0 ? 3000 : 900);
      const file = `${loop.name}-${String(i).padStart(2, '0')}`;
      await capture(file);
      frames.push({ file: `${file}.png`, label: step.label ?? '', caption: step.caption, hold: step.hold });
    }
    await press('Escape');
    fs.writeFileSync(
      path.join(out, `${loop.name}.json`),
      JSON.stringify({ kind: 'loop', name: loop.name, width: loop.width, frames }, null, 2),
    );
  });

  it('takes the stills', async () => {
    for (const still of shoot.stills) {
      const was = await browser.getWindowSize();
      if (still.window) await browser.setWindowSize(...still.window);
      if (still.view === 'library') await toLibrary();
      else {
        await openRoll(still.roll!);
        await toFrame(still.roll!, still.frame!);
        if (still.view === 'edit') {
          await press('KeyZ');
          await browser.$('[data-component="LightTable"]').waitForExist();
        }
      }
      await press(...(still.keys ?? []));
      if (still.strip !== undefined)
        await browser.execute((row) => {
          const el = document.querySelector<HTMLElement>(`[data-strip-row="${row}"]`);
          let sc = el?.parentElement ?? null;
          while (sc && sc.scrollHeight <= sc.clientHeight) sc = sc.parentElement;
          if (el && sc) sc.scrollTop = el.offsetTop - 16;
        }, still.strip);
      await settle(2500);
      await capture(still.name);
      fs.writeFileSync(
        path.join(out, `${still.name}.json`),
        JSON.stringify({ kind: 'still', name: still.name, width: still.width, file: `${still.name}.png` }, null, 2),
      );
      // Back to where each still starts from: Edit closed, the library's view as it was.
      if (still.view === 'edit') await press('KeyZ');
      if (still.keys?.length) await press(...still.keys);
      if (still.window) await browser.setWindowSize(was.width, was.height);
    }
  });
});
