// What the app says of GPU previews (FR-VIEW-05): the self-test's result in
// Preferences, and the toast after running it again.
import type { PreviewMode } from '../backend/contract.gen';

/**
 * A GPU's name as people know it, from what WebGL reports: ANGLE's wrapping
 * taken off ("ANGLE (Apple, ANGLE Metal Renderer: Apple M5 Pro, Unspecified
 * Version)" is "Apple M5 Pro").
 */
export function gpuName(reported: string): string {
  const angle = /^ANGLE \([^,]*, (.*?)(?:, [^,]*)?\)$/.exec(reported);
  const name = (angle ? angle[1] : reported)
    .replace(/^ANGLE \w+ Renderer: /, '')
    .replace(/ (Direct3D|OpenGL|Vulkan|Metal).*$/, '')
    .trim();
  return name || reported;
}

/** Where previews are drawn, as the end of a sentence. */
const drawnOn = (m: PreviewMode) => (m.gpu ? 'previews use the GPU' : 'previews use the CPU');

/** Preferences' "GPU self-test" line. */
export function selfTestText(m: PreviewMode): string {
  const s = m.status;
  switch (s.type) {
    case 'untested':
      return 'Not run yet';
    case 'unavailable':
      return `UNAVAILABLE · ${s.reason} — ${drawnOn(m)}`;
    case 'lost':
      return `LOST · the GPU stopped drawing — ${drawnOn(m)}`;
    case 'tested':
      return s.passed
        ? `PASSED · ${gpuName(s.renderer)} · ${s.ms.toFixed(1)} ms per preview`
        : `FAILED · ΔE up to ${s.max.toFixed(1)} on ${gpuName(s.renderer)} — ${drawnOn(m)}`;
  }
}

/** Whether that line is a warning. */
export const selfTestFailed = (m: PreviewMode) =>
  m.status.type !== 'untested' && !(m.status.type === 'tested' && m.status.passed);

/** The toast after "Run the self-test again". */
export const selfTestToast = (m: PreviewMode) =>
  m.status.type === 'tested' && m.status.passed
    ? `GPU self-test passed · ${m.status.ms.toFixed(1)} ms per preview`
    : `GPU self-test failed — ${drawnOn(m)}`;
