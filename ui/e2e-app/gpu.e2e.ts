// GPU previews on the real app (FR-VIEW-05): SPEC §12's parity tests, and
// NFR-PERF-07's time from a correction keypress to the GPU's draw.
//
// Parity: every frame of the fixture roll, drawn by the GPU at step 0 and
// at each extreme step (D, C, M, Y and S at ±40, K at ±10), then a B&W
// variant's at D, S and K; each read back and judged by the engine
// against its own lossless render (the `e2e` build's `e2e_parity`).
import { browser, expect } from '@wdio/globals';
import { importRoll, percentile, press, text } from './app';
import { slow } from './slow';

/** CI's runners draw in software: well above NFR-PERF-07's 20 ms, but still a check. */
const MAX_DRAW_MS = Number(process.env.FC_E2E_MAX_DRAW_MS ?? 250);

type Step = readonly [control: 'd' | 'c' | 'm' | 'y' | 'k' | 's', direction: 'increase' | 'decrease', presses: number];

/** Step 0, then each step to its limit and back (the core stops it there: 10 × 4 = 40, 3 × 4 > 10). */
const states = (controls: readonly Step[0][]): Step[][] => [
  [],
  ...controls.flatMap((c) => {
    const n = c === 'k' ? 3 : 10;
    return [[[c, 'increase', n]], [[c, 'decrease', n]]] as Step[][];
  }),
];

interface Judged {
  frame: string;
  state: string;
  mean: number;
  max: number;
}

/**
 * In the app: the active frame reset, these steps applied with the core's
 * actions, then the GPU's drawing of the result judged. Retried while the
 * GPU hasn't drawn the latest revision yet.
 */
async function judge(steps: Step[]): Promise<[number, number] | string> {
  return browser.execute(
    async (steps: Step[], wait: number): Promise<[number, number] | string> => {
      const invoke = window.__TAURI_INTERNALS__.invoke;
      const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
      // None until the frame's detail density has come.
      let first = window.halidGpu.readBack();
      for (
        const until = performance.now() + wait;
        !first && performance.now() < until;
        first = window.halidGpu.readBack()
      )
        await sleep(20);
      if (!first) return 'nothing drawn on the GPU';
      const frame = first.draw.ref.frame;
      const act = (action: unknown) => invoke('dispatch', { command: { type: 'applyAction', frame, action } });
      await act({ type: 'reset' });
      for (const [control, direction, n] of steps)
        for (let i = 0; i < n; i++) await act({ type: 'step', control, direction, coarse: true });
      const until = performance.now() + wait;
      while (performance.now() < until) {
        const r = window.halidGpu.readBack();
        if (!r) {
          await sleep(20);
          continue;
        }
        const headers = {
          'fc-scan': r.draw.ref.scan,
          'fc-variant': r.draw.ref.variant,
          'fc-frame': r.draw.ref.frame,
          'fc-rev': String(r.draw.rev),
        };
        try {
          return (await invoke('e2e_parity', r.pixels, { headers })) as [number, number];
        } catch (e) {
          if (!String(e).includes('stale')) return String(e);
          await sleep(20);
        }
      }
      return 'the GPU never drew the latest revision';
    },
    steps,
    slow(10_000),
  );
}

async function judgeFrames(count: number, controls: readonly Step[0][], label: string): Promise<Judged[]> {
  const out: Judged[] = [];
  const start = Date.now();
  for (let i = 0; i < count; i++) {
    if (i > 0) await press('ArrowRight');
    await onGpu();
    for (const s of states(controls)) {
      const state = s.length ? `${s[0][0].toUpperCase()}${s[0][1] === 'increase' ? '+' : '−'}` : 'step 0';
      const r = await judge(s);
      if (typeof r === 'string') throw new Error(`${label} frame ${i + 1}, ${state}: ${r}`);
      out.push({ frame: `${label} ${i + 1}`, state, mean: r[0], max: r[1] });
    }
    const worst = Math.max(...out.slice(-states(controls).length).map((r) => r.max));
    console.log(
      `${label} frame ${i + 1}: worst max ΔE ${worst.toFixed(3)} · ${((Date.now() - start) / 1000).toFixed(0)} s`,
    );
  }
  await judge([]);
  return out;
}

/** Edit drawn on the GPU, or why not: Preferences' self-test line. */
async function onGpu() {
  const drawn = () => browser.execute(() => !!document.querySelector('[data-component="GpuFrame"]'));
  if (await browser.waitUntil(drawn, { timeout: 30_000 }).catch(() => false)) return;
  await press('Ctrl+Comma');
  const why = await text('[data-component="PreferencesSheet"]');
  await press('Escape');
  throw new Error(`Edit isn’t drawn on the GPU: ${why}`);
}

describe('GPU previews', function () {
  // The parity pass's 510 renders take minutes on a runner that draws in
  // software: past mocha's two-minute default. (WebdriverIO's wrapper
  // ignores a test's own this.timeout.)
  this.timeout(30 * 60_000);

  before(async () => {
    await importRoll('Gpu', '2026-09-02');
    await press('KeyO');
    await expect(browser.$('[data-component="ReviewGrid"]')).toBeExisting();
    await press('KeyZ');
    await expect(browser.$('[data-component="LightTable"]')).toBeExisting();
  });

  it('draw Edit’s frame once the self-test has passed', async () => {
    await onGpu();
    await browser.waitUntil(() => browser.execute(() => !!window.halidGpu.readBack()), {
      timeout: 60_000,
      timeoutMsg: 'the GPU never drew a frame',
    });
    await expect(browser.$('[data-component="CpuPreviewBadge"]')).not.toBeExisting();
  });

  it('draws every frame as the CPU does, at step 0 and at the extremes (SPEC §12)', async () => {
    const colour = await judgeFrames(36, ['d', 'c', 'm', 'y', 's', 'k'], 'C-41');
    // A B&W variant: one channel, no matrix.
    await browser.execute(async () => {
      const frame = window.halidGpu.readBack()!.draw.ref.frame;
      await window.__TAURI_INTERNALS__.invoke('dispatch', {
        command: {
          type: 'applyAction',
          frame,
          action: { type: 'control', control: 'process', op: { type: 'set', value: 'bw' } },
        },
      });
    });
    await press('Home');
    const bw = await judgeFrames(6, ['d', 's', 'k'], 'B&W');
    const all = [...colour, ...bw];
    const mean = Math.max(...all.map((r) => r.mean));
    const max = all.reduce((a, b) => (b.max > a.max ? b : a));
    console.log(
      `GPU parity: ${all.length} renders; ΔE2000 worst mean ${mean.toFixed(3)}, worst max ${max.max.toFixed(3)} (${max.frame}, ${max.state})`,
    );
    for (const r of all) {
      expect(r.mean).toBeLessThanOrEqual(0.5);
      expect(r.max).toBeLessThanOrEqual(2.0);
    }
  });

  it(`draws a correction keypress within ${MAX_DRAW_MS} ms (NFR-PERF-07)`, async () => {
    await onGpu();
    // In batches, each well within WebDriver's script timeout. A hidden test
    // window pauses animation frames, so this times the draw itself: the
    // frame's commands handed to the GPU, which the browser shows at its
    // next paint.
    const times: number[] = [];
    // Batches of an even number of presses, so D ends where it began.
    for (let batch = 0; batch < 4; batch++)
      times.push(
        ...(await browser.execute(async (): Promise<number[]> => {
          const canvas = () => document.querySelector('[data-component="GpuFrame"]')!;
          const out: number[] = [];
          for (let i = 0; i < 26; i++) {
            const [key, code] = i % 2 ? ['s', 'KeyS'] : ['w', 'KeyW'];
            const drawn = new Promise((r) => canvas().addEventListener('fc-drawn', r, { once: true }));
            const t = performance.now();
            const target = document.activeElement ?? document.body;
            for (const type of ['keydown', 'keyup'])
              target.dispatchEvent(new KeyboardEvent(type, { key, code, bubbles: true, cancelable: true }));
            await drawn;
            out.push(performance.now() - t);
            await new Promise((r) => setTimeout(r, 30));
          }
          return out;
        })),
      );
    console.log(
      `keypress to GPU draw: p50 ${percentile(times, 50).toFixed(1)} ms, p95 ${percentile(times, 95).toFixed(1)} ms, max ${percentile(times, 100).toFixed(1)} ms`,
    );
    expect(percentile(times, 95)).toBeLessThan(MAX_DRAW_MS);
  });

  it('at fit draws from a sharp density once the frame settles, the next frame’s fetched ahead, and a correction draws from it at once (§9.4)', async () => {
    await onGpu();
    const gpu = () =>
      browser.execute(() => {
        const g = window.halidGpu;
        const canvas = document.querySelector<HTMLCanvasElement>('canvas[data-component="GpuFrame"]');
        const frame = canvas?.getAttribute('data-frame') ?? '';
        // The device pixels the canvas covers on screen, and its own.
        const r = canvas?.getBoundingClientRect();
        const shown = r ? [r.width, r.height].map((v) => Math.round(v * devicePixelRatio)) : [0, 0];
        const pixels = canvas ? [canvas.width, canvas.height] : [0, 0];
        return { size: g.densitySize(), rev: g.drawnRev(), sharp: g.sharpFrames(), frame, shown, pixels };
      });
    // Settled: the frame on show from its sharp density, at the screen's size (the fixture's detail,
    // 600 px across, is narrower than any window), then the next frame's, ahead of time.
    await browser.waitUntil(
      async () => {
        const g = await gpu();
        return g.size[0] > 600 && g.sharp.length === 2;
      },
      { timeout: 20_000, timeoutMsg: `no sharp density, or none ahead: ${JSON.stringify(await gpu())}` },
    );
    const on = await gpu();
    // One to one: the canvas has exactly the sharp density's pixels, and they're the device pixels it covers, or
    // the frame's own where it has fewer (the fixture's frames are 1200 × 800, a window's often more).
    expect(on.pixels).toEqual(on.size);
    const [[w, h], [sw, sh]] = [on.size, on.shown];
    expect((w === sw && h === sh) || (w < sw && h < sh)).toBe(true);
    // Stepping on: the next frame is sharp from its first draw.
    const first = await browser.execute(async () => {
      const g = window.halidGpu;
      const drawn = new Promise<string>((r) =>
        document.addEventListener(
          'fc-drawn',
          (e) => r((e as CustomEvent<{ ref: { frame: string } }>).detail.ref.frame),
          { once: true },
        ),
      );
      const target = document.activeElement ?? document.body;
      for (const type of ['keydown', 'keyup'])
        target.dispatchEvent(
          new KeyboardEvent(type, { key: 'ArrowRight', code: 'ArrowRight', bubbles: true, cancelable: true }),
        );
      return { frame: await drawn, size: g.densitySize() };
    });
    expect(first.frame).not.toEqual(on.frame);
    expect(on.sharp).toContain(first.frame);
    expect(first.size[0]).toBeGreaterThan(600);
    expect(first.size).toEqual(on.size);
    // A correction only changes the look: drawn at once, from the same sharp density.
    const before = await gpu();
    await press('KeyW');
    await browser.waitUntil(async () => (await gpu()).rev > before.rev, {
      timeoutMsg: 'the correction was never drawn',
    });
    expect((await gpu()).size).toEqual(first.size);
    await press('KeyS');
    // Zoomed in, tiles; back at fit, none of them stays over the GPU's draw.
    await press('Ctrl+Equal', 'Ctrl+Equal', 'Ctrl+Equal', 'Ctrl+Equal');
    await browser.waitUntil(() => browser.$('[data-role="full-res"]').isExisting(), {
      timeout: 20_000,
      timeoutMsg: 'no tiles zoomed in',
    });
    await press('Ctrl+Digit0');
    await expect(browser.$('[data-role="full-res"]')).not.toBeExisting();
    await expect(browser.$('[data-role="full-res-loading"]')).not.toBeExisting();
  });

  it('falls back to the CPU when the context is lost, and comes back after the self-test passes again', async () => {
    await onGpu();
    await browser.execute(() => {
      const canvas = document.querySelector<HTMLCanvasElement>('[data-component="GpuFrame"]')!;
      canvas.getContext('webgl2')!.getExtension('WEBGL_lose_context')!.loseContext();
    });
    await expect(browser.$('[data-component="CpuPreviewBadge"]')).toBeExisting();
    await expect(browser.$('[data-component="GpuFrame"]')).not.toBeExisting();
    await press('Ctrl+Comma');
    await expect(browser.$('[data-component="PreferencesSheet"]')).toHaveText(
      expect.stringContaining('LOST · the GPU stopped drawing'),
    );
    await browser.$('button=Run the self-test again').click();
    await expect(browser.$('[data-component="PreferencesSheet"]')).toHaveText(
      expect.stringMatching(/PASSED · .+ ms per preview/),
    );
    await press('Escape');
    await expect(browser.$('[data-component="CpuPreviewBadge"]')).not.toBeExisting();
    await expect(browser.$('[data-component="GpuFrame"]')).toBeExisting();
  });
});
