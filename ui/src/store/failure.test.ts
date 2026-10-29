// When something goes wrong (NFR-REL-03): what nothing else caught goes in
// the log and the user hears of it; the engine stopping takes the window.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { EngineStopped } from '../backend';
import { recorded } from '../backend/mock';
import { s } from '../test/edit';
import { catchFailures } from './failure';

/** A promise rejected with nothing to handle it, as the window hears of it. */
function rejected(reason: unknown) {
  const e = new Event('unhandledrejection');
  Object.assign(e, { reason });
  window.dispatchEvent(e);
}

afterEach(() => vi.restoreAllMocks());

describe('failures', () => {
  it('logs what nothing caught and says so; the engine stopping takes the window', () => {
    const stop = catchFailures(s().fail, s().toast);
    rejected(new Error('a bug'));
    expect(recorded.logged.at(-1)).toMatch(/a bug/);
    expect(s().toastMsg).toMatch(/^Something went wrong — it’s in the log/);
    expect(s().failure).toBeNull();
    rejected(new EngineStopped());
    expect(s().failure).toEqual({ kind: 'stopped' });
    stop();
  });

  it('copies what a bug report needs', async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>(async () => {});
    Object.assign(navigator, { clipboard: { writeText } });
    await s().openScan('cs', 0);
    await s().copyDiagnostics();
    expect(writeText.mock.calls[0][0]).toMatch(/^Halid mock on browser\n[^]*Camera: Nikon Z 6II\nLog: none$/);
    expect(s().toastMsg).toBe('Diagnostics copied — paste them into your report');
  });
});
