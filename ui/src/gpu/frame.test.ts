// The GPU frame's densities (§9.4); jsdom has no WebGL2, so the renderer and the engine's bytes are stand-ins.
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

// Fresh, with the stand-ins: the test setup has loaded the app's own already.
async function frame() {
  vi.resetModules();
  const bytes = async () => new ArrayBuffer(0);
  const { startBackend } = await import('../backend');
  await startBackend(
    async () => ({ previews: { gpu: { density: bytes, look: bytes, sharp: bytes } } }) as unknown as Backend,
  );
  return (await import('./frame')).gpuFrame();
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
});
