// Bringing back earlier settings (FR-DATA-08), on the rendered app and the
// mock: CineStill's folder, its roll removed and the folder imported again
// with Start over, so its settings were set aside. The new scan's roll page
// offers them, and brings them back in its place, its own set aside in turn.
import { act, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { createMockBackend } from '../../backend/mock';
import { startSession } from '../../store/session';
import { d, press, s, settle } from '../../test/edit';

const FOLDER = '/Users/eva/Scans/2026-09 cinestill';
const dialog = () => document.querySelector('[data-component="BringBackDialog"]')?.textContent ?? '';
const earlier = () => [...document.querySelectorAll('[data-component="EarlierSettings"]')].map((e) => e.textContent);

/** CineStill's folder started over at import: the new scan's roll page. */
async function startedOver() {
  await startSession(() => createMockBackend());
  render(<App />);
  await settle();
  s().openRoll('cs');
  await act(() => s().removeCur());
  await act(async () => {
    s().goImport();
    await s().readFolder(FOLDER);
  });
  await press('Enter');
  await press('KeyS');
  await act(async () => {
    s().impSet({ step: 'setup' });
    await s().changeImport({ flat: 'none' });
    await s().impNext();
  });
  await settle();
  const { roll, scan } = s().imp.imported!;
  act(() => s().openRoll(roll));
  await settle();
  return { roll, scan };
}

describe('earlier settings, set aside by start over', () => {
  it('show on the scan’s card, and come back in its place, its own set aside in turn', async () => {
    const { roll, scan } = await startedOver();
    expect(earlier()).toHaveLength(1);
    expect(earlier()[0]).toMatch(
      /^EARLIER SETTINGSCineStill 400D · Sep 2026 · 36 frames · last saved 24 Sep 2026 · \d\d:40Bring back…$/,
    );
    screen.getByRole('button', { name: 'Bring back…' }).click();
    await settle();
    expect(s().overlay).toBe('bringBack');
    expect(dialog()).toContain('Bring back Scan 1’s earlier settings?');
    expect(dialog()).toContain(`${FOLDER}/.halid.previous`);
    await press('Enter');
    expect(s().overlay).toBeNull();
    expect(s().rollId).toBe('cs');
    expect(s().rowSel).toEqual({ scan: 'cs-1', variant: 'default' });
    expect(d().rolls[roll]).toBeUndefined();
    expect(d().rolls.cs.scans.map((e) => e.id)).toEqual(['cs-1']);
    expect(s().toastMsg).toBe(
      'The earlier settings are back — the ones before are kept beside the RAW files, in .halid.previous-2',
    );
    await settle();
    // The started-over scan's, set aside in turn, can come back the same way.
    expect(earlier()).toHaveLength(1);
    await act(() => s().askBringBack('cs-1'));
    expect(s().bringingBack?.earlier.name).toBe('previous-2');
    expect(s().bringingBack?.earlier.settings).toMatchObject({ type: 'saved', scan: { scan } });
  });

  it('closed, change nothing', async () => {
    const { roll, scan } = await startedOver();
    await act(() => s().askBringBack(scan));
    expect(s().overlay).toBe('bringBack');
    await press('Escape');
    expect(s().overlay).toBeNull();
    expect(d().rolls[roll].scans.map((e) => e.id)).toEqual([scan]);
    expect(d().rolls.cs).toBeUndefined();
  });

  it('none: the scan says so, and nothing opens', async () => {
    await startSession(() => createMockBackend());
    render(<App />);
    await settle();
    s().openRoll('cs');
    await settle();
    expect(earlier()).toEqual([]);
    await act(() => s().askBringBack('cs-1'));
    expect(s().overlay).toBeNull();
    expect(s().toastMsg).toBe('This scan has no earlier settings to bring back');
  });
});
