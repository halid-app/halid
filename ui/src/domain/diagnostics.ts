// Copy diagnostics (FR-HELP-05): what a bug report needs to know of this
// machine, as text to paste into it. Nothing is sent: the user does that.
import type { AppInfo } from '../backend/client';
import type { GpuStatus, PreviewMode } from '../backend/contract.gen';

/** The GPU self-test's result (FR-VIEW-05), in words. */
function gpuText(s: GpuStatus): string {
  switch (s.type) {
    case 'untested':
      return 'not run';
    case 'unavailable':
      return `unavailable (${s.reason})`;
    case 'tested':
      return `${s.passed ? 'passed' : 'failed'} on ${s.renderer}, ${s.ms.toFixed(1)} ms per preview, ΔE mean ${s.mean.toFixed(2)}, max ${s.max.toFixed(2)}`;
    case 'lost':
      return 'its context was lost';
  }
}

/** The version, the OS, the GPU and its self-test, the open scan's camera, and the log's path. */
export function diagnosticsText(info: AppInfo, preview: PreviewMode, camera: string | null): string {
  return [
    `Halid ${info.version} on ${info.os}`,
    `Previews: ${preview.gpu ? 'GPU' : 'CPU'}${preview.fallback ? ', falling back from the GPU' : ''}`,
    `GPU self-test: ${gpuText(preview.status)}`,
    `Camera: ${camera ?? 'no scan open'}`,
    `Log: ${info.logPath ?? 'none'}`,
  ].join('\n');
}
