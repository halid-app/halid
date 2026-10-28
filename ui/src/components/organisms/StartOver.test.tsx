// "Start over" (#224) on the rendered app and the mock: the CineStill scan's
// settings are damaged with no good copy. Its roll page says why and where,
// shows them in the folder, and starts the scan over when asked; nothing
// else opens it.
import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { createMockBackend, recorded } from '../../backend/mock';
import { REVEAL } from '../../domain/exportJobs';
import { startSession } from '../../store/session';
import { d, press, s, settle } from '../../test/edit';

const FOLDER = '/Users/eva/Scans/2026-09 cinestill';
const dialog = () => document.querySelector('[data-component="Dialog"]')?.textContent ?? '';

async function start() {
  recorded.revealed.length = 0;
  await startSession(() => createMockBackend({ damaged: true }));
  render(<App />);
  await settle();
}

/** CineStill's roll page, its scan read and found damaged. */
async function rollPage() {
  await start();
  s().openRoll('cs');
  await settle();
  expect(d().unreadable['cs-1']).toEqual({ type: 'damaged', file: `${FOLDER}/.halid/scan.json` });
}

describe('a scan whose settings are damaged with no good copy', () => {
  it('says so on its roll page, and shows them in the folder', async () => {
    await rollPage();
    expect(screen.getByText('SETTINGS CAN’T BE READ')).toBeTruthy();
    expect(screen.getByText(FOLDER)).toBeTruthy();
    expect(
      screen.getByText('scan.json is damaged, and has no good copy to come back from. Nothing was changed.'),
    ).toBeTruthy();
    screen.getByRole('button', { name: REVEAL }).click();
    await settle();
    expect(recorded.revealed).toEqual([`${FOLDER}/.halid/scan.json`]);
  });

  it('starts over when asked: the same scan of the roll, every frame from auto', async () => {
    await rollPage();
    screen.getByRole('button', { name: 'Start over…' }).click();
    await settle();
    expect(s().overlay).toBe('startOver');
    expect(dialog()).toContain('Start Scan 1 over?');
    expect(dialog()).toContain('Nothing is deleted.');
    await press('Enter');
    expect(s().overlay).toBeNull();
    expect(s().toastMsg).toBe(
      'Started Scan 1 over — its old settings are kept beside the RAW files, in .halid.damaged',
    );
    expect(d().unreadable).toEqual({});
    expect(screen.queryByText('SETTINGS CAN’T BE READ')).toBeNull();
    expect(d().rolls.cs.scans.map((e) => e.id)).toEqual(['cs-1']);
    await press('Enter');
    expect(s().screen).toBe('scan');
    expect(new Set(Object.values(d().frames).map((f) => f.edit.state))).toEqual(new Set(['auto']));
  });

  it('asks first: Esc leaves it as it is', async () => {
    await rollPage();
    screen.getByRole('button', { name: 'Start over…' }).click();
    await settle();
    await press('Escape');
    expect(s().overlay).toBeNull();
    expect(d().unreadable['cs-1']?.type).toBe('damaged');
  });

  it('opened from the library, shows its roll page instead', async () => {
    await start();
    await s().openScan('cs');
    await settle();
    expect(s().screen).toBe('roll');
    expect(s().rollId).toBe('cs');
    expect(s().toastMsg).toBe('scan.json is damaged, and has no good copy to come back from. Nothing was changed');
    expect(screen.getByRole('button', { name: 'Start over…' })).toBeTruthy();
  });
});
