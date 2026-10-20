import { describe, expect, it } from 'vitest';
import type { StateProblem } from '../backend/contract.gen';
import { errorText } from './messages';
import { restoredText } from './session';

describe('saved settings that can’t be read (NFR-REL-02)', () => {
  const text = (problem: StateProblem) => errorText({ type: 'unreadableState', problem });

  it('says why, and that nothing was changed', () => {
    expect(text({ type: 'newer', file: '/scans/a/.filmconv/scan.json', found: 9, supported: 4 })).toBe(
      'These settings were saved by a newer version of the app — update it to open them. Nothing was changed',
    );
    expect(text({ type: 'damaged', file: '/scans/a/.filmconv/variants/default.json', error: 'EOF' })).toBe(
      'default.json is damaged, and has no good copy to come back from. Nothing was changed',
    );
    expect(text({ type: 'unreadable', file: '/scans/a/.filmconv/scan.json', error: 'Permission denied' })).toBe(
      'Can’t read scan.json: Permission denied. Nothing was changed',
    );
  });

  it('names the files that came back from their last good copy', () => {
    expect(restoredText(['/scans/a/.filmconv/scan.json'])).toBe(
      'scan.json was damaged and came back from the last good copy — the latest change may be missing',
    );
    expect(restoredText(['/d/library.json', '/d/variants/default.json'])).toMatch(
      /^library\.json, default\.json were damaged/,
    );
  });
});
