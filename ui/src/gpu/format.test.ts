// The GPU's formats across the two languages: the patches the core writes
// (halid_core::gpu, through the mock's WebAssembly build of it), read by
// the renderer's decoder. A change on one side fails here on every PR,
// not only in the real app's GPU tests.
import { describe, expect, it } from 'vitest';
import { backend } from '../backend';
import { bufferOf, decodeDensity, decodeLook, FormatError } from './format';

const patches = async () => {
  const reply = await backend().call({ type: 'gpuFixtures' });
  if (reply.type !== 'gpuFixtures') throw new Error(reply.type);
  return reply;
};

describe('the GPU formats, as Rust writes them', () => {
  it('reads the C-41 and B&W self-test patches: a density and its look', async () => {
    const { c41, bw } = await patches();
    const colour = decodeDensity(bufferOf(c41.density));
    expect([colour.width, colour.height, colour.channels]).toEqual([64, 48, 4]);
    expect(colour.data.every(Number.isFinite)).toBe(true);
    const look = decodeLook(bufferOf(c41.look));
    expect([look.channels, look.mono, look.tables.length]).toEqual([3, false, 3 * look.size]);
    expect(look.ends.every((v) => Number.isFinite(v))).toBe(true);
    const grey = decodeDensity(bufferOf(bw.density));
    expect([grey.width, grey.height, grey.channels]).toEqual([64, 48, 1]);
    const greyLook = decodeLook(bufferOf(bw.look));
    expect([greyLook.channels, greyLook.mono]).toEqual([1, true]);
  });

  it('refuses what it can’t read: another magic, another version, the wrong size', async () => {
    const { c41 } = await patches();
    const bytes = [...c41.density];
    const wrongMagic = bytes.slice();
    wrongMagic[0] = 0x58;
    expect(() => decodeDensity(bufferOf(wrongMagic))).toThrow(FormatError);
    const wrongVersion = bytes.slice();
    wrongVersion[4] = 9;
    expect(() => decodeDensity(bufferOf(wrongVersion))).toThrow(FormatError);
    expect(() => decodeDensity(bufferOf(bytes.slice(0, -4)))).toThrow(FormatError);
    expect(() => decodeLook(bufferOf(c41.density))).toThrow(FormatError);
  });
});
