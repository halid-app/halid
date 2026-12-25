import { describe, expect, it } from 'vitest';
import { diagnosticsText } from './diagnostics';

describe('Copy diagnostics (FR-HELP-05)', () => {
  it('names the version, the OS, the GPU and its self-test, the camera and the log', () => {
    const info = {
      version: '0.1.0',
      os: 'macos aarch64',
      logPath: '/Users/eva/Library/Logs/halid/halid.log',
      updates: true,
    };
    const preview = {
      gpu: true,
      fallback: false,
      status: { type: 'tested' as const, renderer: 'Apple M1', ms: 3.21, mean: 0.12, max: 0.8, passed: true },
    };
    expect(diagnosticsText(info, preview, 'Nikon Z 6II')).toBe(
      [
        'Halid 0.1.0 on macos aarch64',
        'Previews: GPU',
        'GPU self-test: passed on Apple M1, 3.2 ms per preview, ΔE mean 0.12, max 0.80',
        'Camera: Nikon Z 6II',
        'Log: /Users/eva/Library/Logs/halid/halid.log',
      ].join('\n'),
    );
    const cpu = { gpu: false, fallback: true, status: { type: 'lost' as const } };
    expect(diagnosticsText({ ...info, logPath: null }, cpu, null)).toMatch(
      /Previews: CPU, falling back from the GPU\nGPU self-test: its context was lost\nCamera: no scan open\nLog: none$/,
    );
  });
});
