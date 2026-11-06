// NFR-PERF-02 on the real app: every kind of change in Edit shows at full
// detail within 100 ms (p95), on 24 MP files. Timed in the page, from the
// key event to the frame on screen: the GPU's draw handed to the browser
// (`fc-drawn`), or the CPU's detail decoded. Report-only, like the
// benchmarks: the numbers go in docs/performance.md.
import { browser, expect } from '@wdio/globals';
import type { ImportTarget } from '../src/backend/contract.gen';
import { dispatch, percentile, press, toLibrary } from './app';

/** Keys (or the clipboard's Paste) sent in the page, timed to the frame on screen. */
const timed = (steps: readonly string[], mode: 'gpu' | 'cpu') =>
  browser.executeAsync(
    (steps: string[], mode: string, done: (ms: number) => void) => {
      // A frame newer than any on show: closing a mode (crop) redraws the one before first,
      // and while the mode is open only its view is (view=frame, at its own size), at the frame's revision.
      const table = document.querySelector('[data-component="LightTable"]')!;
      const revOf = (src: string) => Number(/[?&]rev=(\d+)/.exec(src)?.[1] ?? -1);
      const all = () =>
        [...table.querySelectorAll('img')].filter((im) => im.src.includes('size=detail') || im.src.includes('view='));
      const details = () => all().filter((im) => !im.src.includes('view='));
      const before = Math.max(-1, ...all().map((im) => revOf(im.src)));
      const shown = () => details().some((im) => revOf(im.src) > before && im.complete && im.naturalWidth > 0);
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
      const end = () => done(performance.now() - t);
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
  );

/** Tab until the control `id` has focus. */
async function focusControl(id: string) {
  for (let i = 0; i < 20; i++) {
    const at = await browser.execute(
      () => document.activeElement?.closest('[data-ctl]')?.getAttribute('data-ctl') ?? null,
    );
    if (at === id) return;
    await press('Tab');
  }
  throw new Error(`never reached ${id}`);
}

const settle = () => browser.pause(150);

function report(mode: string, name: string, times: number[]) {
  const p95 = percentile(times, 95);
  console.log(
    `${mode} · ${name.padEnd(12)} p50 ${percentile(times, 50).toFixed(1)} ms, p95 ${p95.toFixed(1)} ms, max ${Math.max(...times).toFixed(1)} ms`,
  );
  return p95;
}

describe('every change in Edit at full detail (NFR-PERF-02)', function () {
  this.timeout(30 * 60_000);
  const N = 20;
  /** From the import's command to its first screen of converted thumbnails in the library (NFR-PERF-04). */
  let imported = 0;

  before(async () => {
    const meta = {
      id: '',
      name: 'Perf',
      stock: null,
      format: '35mm',
      shot: { start: '2026-09-06' },
      camera: '',
      lens: '',
      notes: '',
    };
    const target = { type: 'newRoll', meta } as ImportTarget;
    const t = Date.now();
    await dispatch({
      type: 'importScan',
      path: process.env.FC_PERF_ROLL!,
      target,
      setup: null,
      recipe: null,
      scanDate: null,
      startOver: false,
    });
    await toLibrary();
    await browser.waitUntil(
      () =>
        browser.execute(() => {
          const row = document.querySelector('[data-component="LibraryRollRow"]');
          const strip = row?.querySelector('[data-strip]')?.getBoundingClientRect();
          const shown = [...(row?.querySelectorAll('img') ?? [])].filter((im) => {
            const r = im.getBoundingClientRect();
            return strip && r.right > strip.left && r.left < strip.right;
          });
          return (
            shown.length > 0 && shown.every((im) => im.src.includes('/thumb/') && im.complete && im.naturalWidth > 0)
          );
        }),
      { interval: 20, timeout: 60_000, timeoutMsg: 'the converted thumbnails never showed' },
    );
    imported = Date.now() - t;
    await press('KeyO');
    await expect(browser.$('[data-component="ReviewGrid"]')).toBeExisting();
    await press('KeyZ');
    for (let i = 0; i < 6; i++) await press('ArrowRight'); // frame 7
    // Every frame rendered: the roll analysed, nothing else in the queue.
    await browser.pause(15_000);
  });

  it('meets M1’s targets again: the import, a keypress’s tile, the next strip', async () => {
    console.log(`import → converted thumbnails on screen: ${imported} ms`);
    await dispatch({ type: 'setPreference', control: 'previewRendering', op: { type: 'set', value: 'cpu' } });
    await settle();
    // NFR-PERF-01: a step to its tile on screen (the CPU's; the GPU draws the detail itself).
    const tile = (key: string) =>
      browser.executeAsync((key: string, done: (ms: number) => void) => {
        const table = document.querySelector('[data-component="LightTable"]')!;
        const tiles = () => [...table.querySelectorAll('img')].filter((im) => im.src.includes('size=tile'));
        const before = new Set(tiles().map((im) => im.src));
        const t = performance.now();
        const check = () => {
          if (!tiles().some((im) => !before.has(im.src) && im.complete && im.naturalWidth > 0)) return;
          observer.disconnect();
          table.removeEventListener('load', check, true);
          done(performance.now() - t);
        };
        const observer = new MutationObserver(check);
        observer.observe(table, { subtree: true, childList: true, attributes: true, attributeFilter: ['src'] });
        table.addEventListener('load', check, true);
        const target = document.activeElement ?? document.body;
        for (const type of ['keydown', 'keyup'])
          target.dispatchEvent(
            new KeyboardEvent(type, { key: key.slice(3).toLowerCase(), code: key, bubbles: true, cancelable: true }),
          );
      }, key);
    await press('Digit1');
    const tiles: number[] = [];
    for (let i = 0; i < N; i++) {
      tiles.push(await tile(i % 2 ? 'KeyS' : 'KeyW'));
      await settle();
    }
    report('cpu', 'step → tile', tiles);
    // NFR-PERF-03: Review's strip layout, the next strip's frames on screen: converted (their tiles, rendered
    // ahead), then at their own size (SPEC §9.4: fetched ahead too, from the decoded frame if the proxies are short).
    await press('KeyZ', 'KeyV');
    await expect(browser.$('[data-component="ReviewFocus"]')).toBeExisting();
    await press('KeyK', 'KeyK', 'KeyK', 'KeyK', 'KeyK', 'KeyK');
    await settle();
    const strips: number[] = [];
    const sharp: number[] = [];
    for (let i = 0; i < 5; i++) {
      const shown = await browser.executeAsync((done: (ms: { tiles: number; all: number }) => void) => {
        const view = document.querySelector('[data-component="ReviewFocus"]')!;
        const imgs = () => [...view.querySelectorAll('img')];
        const before = new Set(imgs().map((im) => im.src));
        const t = performance.now();
        let tiles = 0;
        const loaded = (ims: HTMLImageElement[]) =>
          ims.length > 0 && ims.every((im) => !before.has(im.src) && im.complete && im.naturalWidth > 0);
        const check = () => {
          const now = imgs();
          if (!tiles && loaded(now.filter((im) => im.src.includes('size=tile')))) tiles = performance.now() - t;
          if (!loaded(now)) return;
          observer.disconnect();
          view.removeEventListener('load', check, true);
          done({ tiles, all: performance.now() - t });
        };
        const observer = new MutationObserver(check);
        observer.observe(view, { subtree: true, childList: true, attributes: true, attributeFilter: ['src'] });
        view.addEventListener('load', check, true);
        const target = document.activeElement ?? document.body;
        for (const type of ['keydown', 'keyup'])
          target.dispatchEvent(new KeyboardEvent(type, { key: 'j', code: 'KeyJ', bubbles: true, cancelable: true }));
      });
      strips.push(shown.tiles);
      sharp.push(shown.all);
      await settle();
    }
    report('cpu', 'next strip', strips);
    report('cpu', 'next strip, own size', sharp);
    await press('KeyV', 'KeyV', 'KeyZ'); // back to Edit
    expect(imported).toBeGreaterThan(0);
  });

  for (const mode of ['gpu', 'cpu'] as const) {
    it(`on the ${mode.toUpperCase()}`, async () => {
      await dispatch({ type: 'setPreference', control: 'previewRendering', op: { type: 'set', value: mode } });
      await settle();
      const run = async (name: string, each: (i: number) => string[], before?: (i: number) => Promise<void>) => {
        const times: number[] = [];
        for (let i = 0; i < N; i++) {
          await before?.(i);
          times.push(await timed(each(i), mode));
          await settle();
        }
        return report(mode, name, times);
      };
      const p95: number[] = [];
      await press('Digit1');
      p95.push(await run('a step', (i) => [i % 2 ? 'KeyS' : 'KeyW']));
      // The levels' Auto ↔ Locked, then the fine-tune's black point.
      await press('Digit3');
      await focusControl('levels');
      p95.push(await run('level lock', () => ['Space']));
      // Fine-tune on, if a run before left it off.
      const tuning = () => browser.execute(() => !!document.querySelector('[data-ctl="blackR"]'));
      if (!(await tuning())) {
        await focusControl('fineTune');
        await press('Space');
      }
      await focusControl('blackR');
      p95.push(await run('fine-tune', (i) => [i % 2 ? 'ArrowDown' : 'ArrowUp']));
      await press('Escape', 'Digit4');
      await focusControl('straighten');
      p95.push(await run('straighten', (i) => [i % 2 ? 'ArrowDown' : 'ArrowUp']));
      await focusControl('perspective');
      p95.push(await run('perspective', () => ['Space']));
      await press('Escape');
      // A crop: its left edge in, or back out, then committed. Crop mode must be open, and its box
      // moved, before ↵ is timed: otherwise ↵ closes the mode with nothing to commit, or accepts the frame.
      p95.push(
        await run(
          'crop commit',
          () => ['Enter'],
          async (i) => {
            await browser.waitUntil(
              async () => {
                await press('KeyC');
                return browser.$('[data-component="CropBox"]').isExisting();
              },
              { timeout: 10_000, interval: 200, timeoutMsg: 'crop mode never opened' },
            );
            const box = () => browser.$('[data-component="CropBox"]').getAttribute('style');
            const was = await box();
            await press(i % 2 ? 'Alt+ArrowLeft' : 'Alt+Shift+ArrowLeft');
            await browser.waitUntil(async () => (await box()) !== was, { timeoutMsg: 'the crop box never moved' });
          },
        ),
      );
      // A paste: frame 7 copied, stepped (not timed), then pasted back.
      p95.push(
        await run(
          'paste',
          () => ['paste'],
          async () => {
            await browser.execute(() =>
              document.body.dispatchEvent(new Event('copy', { bubbles: true, cancelable: true })),
            );
            await timed(['KeyW'], mode);
            await settle();
          },
        ),
      );
      expect(p95.every((t) => t > 0)).toBe(true);
    });
  }
});
