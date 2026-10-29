import { describe, expect, it } from 'vitest';
import { analysisProblem, fileProblemText, frameProblem, saveProblemText } from './problems';

describe('problems, in words (NFR-REL-03)', () => {
  it('says what went wrong with a file, and with a save', () => {
    expect(fileProblemText('diskFull')).toBe('the disk is full');
    expect(saveProblemText({ type: 'file', problem: 'noPermission' })).toBe('Halid isn’t allowed to open it');
    expect(saveProblemText({ type: 'newer', found: 9, supported: 4 })).toMatch(/^a newer version of Halid saved it/);
    expect(saveProblemText({ type: 'folderGone' })).toBe('its folder is gone');
  });

  it('notes why a frame shows no picture, and why the roll has no base', () => {
    expect(frameProblem({ type: 'unreadable', problem: 'notRaw' })).toEqual({
      label: 'CAN’T READ',
      text: 'Can’t read the RAW file: it isn’t a RAW file Halid reads, or it’s damaged',
    });
    expect(frameProblem({ type: 'notRendered', problem: 'other' }).label).toBe('NOT RENDERED');
    expect(analysisProblem('noBase').label).toBe('NO FILM BASE');
  });
});
