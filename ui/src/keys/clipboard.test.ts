// In Review and Edit, Copy copies the frame's settings (FR-ROLL-01), unless
// the user selected text: a CopyableText's path or error (NFR-PLAT-02).
import { act } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { d, s, settle } from '../test/edit';
import { listenForClipboard } from './clipboard';

const copy = async () => {
  const e = new Event('copy', { cancelable: true });
  window.dispatchEvent(e);
  await settle();
  return e.defaultPrevented;
};

let stop: () => void;
beforeEach(async () => {
  stop = listenForClipboard();
  await act(() => s().openScan('cs', 15)); // the CineStill roll, at frame 16
});
afterEach(() => {
  stop();
  document.getSelection()?.removeAllRanges();
  document.body.replaceChildren();
});

describe('Copy in Review', () => {
  it('copies the frame’s settings', async () => {
    expect(await copy()).toBe(true);
    expect(d().clipboard?.index).toBe(16);
  });

  it('leaves selected text to the browser', async () => {
    const text = document.body.appendChild(document.createElement('span'));
    text.textContent = '/Volumes/Archive/2026-09 cinestill';
    document.getSelection()!.selectAllChildren(text);
    expect(await copy()).toBe(false);
    expect(d().clipboard).toBeFalsy();
  });
});
