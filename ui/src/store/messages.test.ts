import { describe, expect, it } from 'vitest';
import type { StateProblem } from '../backend/contract.gen';
import { errorText } from './messages';
import { restoredText } from './session';

describe('saved settings that can’t be read (NFR-REL-02)', () => {
  const text = (problem: StateProblem) => errorText({ type: 'unreadableState', problem });

  it('says why, and that nothing was changed', () => {
    expect(text({ type: 'newer', file: '/scans/a/.halid/scan.json', found: 9, supported: 4 })).toBe(
      'These settings were saved by a newer version of the app — update it to open them. Nothing was changed',
    );
    expect(text({ type: 'damaged', file: '/scans/a/.halid/variants/default.json' })).toBe(
      'default.json is damaged, and has no good copy to come back from. Nothing was changed',
    );
    expect(text({ type: 'unreadable', file: '/scans/a/.halid/scan.json', problem: 'noPermission' })).toBe(
      'Can’t read scan.json: Halid isn’t allowed to open it. Nothing was changed',
    );
  });

  it('names the files that came back from their last good copy', () => {
    expect(restoredText(['/scans/a/.halid/scan.json'])).toBe(
      'scan.json was damaged and came back from the last good copy — the latest change may be missing',
    );
    expect(restoredText(['/d/library.json', '/d/variants/default.json'])).toMatch(
      /^library\.json, default\.json were damaged/,
    );
  });
});

describe('an accept that waits for a conversion (§5.3)', () => {
  const text = (frames: number[]) => errorText({ type: 'converting', frames });

  it('names the frame, the run of them, or how many', () => {
    expect(text([14])).toBe('Frame 14 is still converting — accept it once done');
    expect(text([5, 6])).toBe('Frames 5–6 are still converting — accept them once done');
    expect(text([3, 8, 21])).toBe('3 frames are still converting — accept them once done');
  });
});
