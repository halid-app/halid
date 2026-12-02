// The GPU self-test (FR-VIEW-05, §9.4): the core judges the renderer's draws of its two patches against its own.
import type { GpuPatch, GpuReport } from '../backend/contract.gen';
import { bufferOf, decodeDensity, decodeLook, type Density } from './format';
import { Renderer } from './renderer';

/** About a detail preview's size. */
const DETAIL = { width: 1600, height: 1067 };

function detailSized(patch: Density): Density {
  const { width, height } = DETAIL;
  const data = new Float32Array(width * height * patch.channels);
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) {
      const from = ((y % patch.height) * patch.width + (x % patch.width)) * patch.channels;
      data.set(patch.data.subarray(from, from + patch.channels), (y * width + x) * patch.channels);
    }
  return { width, height, channels: patch.channels, data };
}

/** In ms, the median of a few, once warmed up. */
function timeDraws(r: Renderer, patch: Density): number {
  r.setDensity(detailSized(patch));
  r.render();
  r.sync();
  const times = Array.from({ length: 5 }, () => {
    const t = performance.now();
    r.render();
    r.sync();
    return performance.now() - t;
  }).sort((a, b) => a - b);
  return times[2];
}

const reason = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function selfTest(patches: { c41: GpuPatch; bw: GpuPatch }): GpuReport {
  let r: Renderer;
  try {
    r = new Renderer(document.createElement('canvas'));
  } catch (e) {
    return { type: 'unavailable', reason: reason(e) };
  }
  try {
    const draw = (p: GpuPatch) => {
      const density = decodeDensity(bufferOf(p.density));
      r.setDensity(density);
      r.setLook(decodeLook(bufferOf(p.look)));
      r.render();
      return { density, pixels: Array.from(r.readPixels()) };
    };
    const c41 = draw(patches.c41);
    const bw = draw(patches.bw).pixels;
    r.setLook(decodeLook(bufferOf(patches.c41.look)));
    const ms = timeDraws(r, c41.density);
    return { type: 'selfTest', renderer: r.name, ms, c41: c41.pixels, bw };
  } catch (e) {
    return { type: 'unavailable', reason: reason(e) };
  } finally {
    r.dispose();
  }
}
