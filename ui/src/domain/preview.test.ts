import { describe, expect, it } from 'vitest';
import type { GpuStatus, PreviewMode } from '../backend/contract.gen';
import { gpuName, selfTestFailed, selfTestText, selfTestToast } from './preview';

const mode = (status: GpuStatus, gpu = false): PreviewMode => ({ gpu, fallback: !gpu, status });
const tested = (passed: boolean): GpuStatus => ({
  type: 'tested',
  renderer: 'Apple M2',
  ms: 4.06,
  mean: 0.1,
  max: passed ? 0.4 : 3.2,
  passed,
});

describe('GPU previews in words', () => {
  it('names GPUs as people know them', () => {
    expect(gpuName('ANGLE (Apple, ANGLE Metal Renderer: Apple M5 Pro, Unspecified Version)')).toBe('Apple M5 Pro');
    expect(gpuName('ANGLE (NVIDIA, NVIDIA GeForce RTX 3080 Direct3D11 vs_5_0 ps_5_0, D3D11)')).toBe(
      'NVIDIA GeForce RTX 3080',
    );
    expect(gpuName('llvmpipe (LLVM 15.0.7, 256 bits)')).toBe('llvmpipe (LLVM 15.0.7, 256 bits)');
    expect(gpuName('Apple GPU')).toBe('Apple GPU');
  });

  it('says what the self-test found, and where previews are drawn', () => {
    expect(selfTestText(mode(tested(true), true))).toBe('PASSED · Apple M2 · 4.1 ms per preview');
    expect(selfTestText(mode(tested(false)))).toBe('FAILED · ΔE up to 3.2 on Apple M2 — previews use the CPU');
    expect(selfTestText(mode(tested(false), true))).toBe('FAILED · ΔE up to 3.2 on Apple M2 — previews use the GPU');
    expect(selfTestText(mode({ type: 'unavailable', reason: 'WebGL2 isn’t available' }))).toBe(
      'UNAVAILABLE · WebGL2 isn’t available — previews use the CPU',
    );
    expect(selfTestText(mode({ type: 'lost' }))).toBe('LOST · the GPU stopped drawing — previews use the CPU');
    expect(selfTestText({ gpu: false, fallback: false, status: { type: 'untested' } })).toBe('Not run yet');
    expect([tested(true), tested(false), { type: 'lost' } as const].map((s) => selfTestFailed(mode(s)))).toEqual([
      false,
      true,
      true,
    ]);
    expect(selfTestToast(mode(tested(true), true))).toBe('GPU self-test passed · 4.1 ms per preview');
    expect(selfTestToast(mode(tested(false)))).toBe('GPU self-test failed — previews use the CPU');
  });
});
