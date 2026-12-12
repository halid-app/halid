// The GPU frame's densities (§9.4); jsdom has no WebGL2, so the renderer and the engine's bytes are stand-ins.
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import type { Backend } from '../backend';

vi.mock('./renderer', () => ({
  Renderer: class {
    whenLost = () => {};
    setDensity() {}
    setLook() {}
    render() {}
    show() {}
    readPixels() {
      return new Uint8Array(4);
    }
  },
}));
vi.mock('./format', () => ({
  decodeDensity: () => ({ width: 1, height: 1, channels: 4, data: new Float32Array(4) }),
  decodeLook: () => ({}),
}));

const bytes = async () => new ArrayBuffer(0);

// Fresh, with the stand-ins: the test setup has loaded the app's own already.
async function frame(gpu: Partial<Record<'look' | 'sharp', (...args: never[]) => Promise<ArrayBuffer>>> = {}) {
  vi.resetModules();
  // The next test's mock backend is loaded fresh too, so it needs the WebAssembly as the setup gives it.
  (await import('../backend/mock/wasm')).setWasmSource(() => readFile(resolve('src/backend/mock/halid_wasm.wasm')));
  const { startBackend } = await import('../backend');
  await startBackend(
    async () => ({ previews: { gpu: { density: bytes, look: bytes, sharp: bytes, ...gpu } } }) as unknown as Backend,
  );
  return (await import('./frame')).gpuFrame();
}

/** A fetch that answers when told. */
function later() {
  let answer = () => {};
  const fetched = new Promise<ArrayBuffer>((r) => (answer = () => r(new ArrayBuffer(0))));
  return { fetched, answer };
}

const ref = (n: number) => ({ scan: 's-1', variant: 'v-1', frame: `f00${n}`, index: n - 1 });

describe('the GPU frame', () => {
  it('keeps the density of the frame being drawn when the next one is fetched (#768)', async () => {
    const gpu = await frame();
    const draw = (n: number) => gpu.draw({ ref: ref(n), density: 'd', rev: n, before: null }, { width: 1, height: 1 });
    await draw(3);
    await draw(1);
    gpu.prefetch(ref(2), 'd', null);
    await draw(2);
    gpu.prefetch(ref(3), 'd', null);
    // Frame 3's is the oldest, and frame 2's is still on show while frame 3 is drawn.
    const drawing = draw(3);
    gpu.prefetch(ref(4), 'd', null);
    expect(await drawing).toBe(true);
    expect(gpu.readBack()?.draw.ref.frame).toBe('f003');
    expect(gpu.detailWidth(ref(3), 'd')).toBe(1);
  });

  it.each([
    ['the latest correction', ref(1)],
    ['the next frame', ref(2)],
  ])('draws %s when the sharp density comes while it is drawn (#768)', async (_, next) => {
    const [sharp, look] = [later(), later()];
    const gpu = await frame({
      sharp: () => sharp.fetched,
      look: (_ref: unknown, rev: number) => (rev === 2 ? look.fetched : bytes()),
    });
    const display = { width: 2, height: 2 };
    const first = { ref: ref(1), density: 'd', rev: 1, before: null };
    await gpu.draw(first, display);
    const settling = gpu.settled(first, { w: 2, h: 2 }, display);
    const latest = gpu.draw({ ref: next, density: 'd', rev: 2, before: null }, display);
    sharp.answer();
    await new Promise((r) => setTimeout(r));
    look.answer();
    await Promise.all([settling, latest]);
    expect(gpu.readBack()?.draw).toMatchObject({ ref: next, rev: 2 });
  });
});
