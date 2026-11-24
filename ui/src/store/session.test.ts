import { describe, expect, it } from 'vitest';
import { createMockBackend } from '../backend/mock';
import type { Command } from '../backend/contract.gen';
import { startSession } from './session';

describe('the session', () => {
  it('checks the scans one at a time, however often the window gets focus meanwhile', async () => {
    // Each check is held until the test lets it go, as on a slow share.
    const checks: (() => void)[] = [];
    await startSession(async () => {
      const b = await createMockBackend();
      return {
        ...b,
        call: (command: Command) =>
          command.type === 'checkScans'
            ? new Promise<void>((done) => checks.push(done)).then(() => b.call(command))
            : b.call(command),
      };
    });
    const focus = () => window.dispatchEvent(new Event('focus'));
    focus();
    focus();
    focus();
    expect(checks).toHaveLength(1);
    checks[0]();
    await expect.poll(() => checks.length).toBe(2);
    checks[1]();
    await new Promise((settled) => setTimeout(settled, 0));
    expect(checks).toHaveLength(2);
  });
});
