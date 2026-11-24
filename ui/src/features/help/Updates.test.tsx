// Opt-in updates (NFR-DIST-02) on the rendered app and the mock: no check
// unless Preferences' Check for updates is on, or Help asks now; a release
// found is offered, and installed only when asked, never during an export.
import { act, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { backend } from '../../backend';
import type { UpdateCheck } from '../../backend/client';
import { keyLabel } from '../../keys/describe';
import { App } from '../../App';
import { createMockBackend, recorded } from '../../backend/mock';
import { runCommand } from '../../commands';
import { startSession } from '../../store/session';
import { d, press, s, settle } from '../../test/edit';

const dialog = () => document.querySelector('[data-component="UpdateDialog"]');

async function start(update?: string) {
  recorded.updateChecks.length = 0;
  recorded.installs.length = 0;
  await startSession(() => createMockBackend({ update }));
  render(<App />);
  await settle();
}

describe('updates', () => {
  it('make no request while Check for updates is off', async () => {
    await start('0.2.0');
    expect(d().preferences?.checkUpdates).toBe(false);
    expect(recorded.updateChecks).toEqual([]);
    // On, a start checks: at most once a day, the app's to say.
    await act(() => s().setPreference('checkUpdates', { type: 'set', value: true }));
    await act(() => s().checkUpdatesAtStart());
    await settle();
    expect(recorded.updateChecks).toEqual([false]);
    expect(dialog()?.textContent).toContain('Halid 0.2.0 is out');
    expect(dialog()?.textContent).toContain("What's new in 0.2.0.");
  });

  it('at start, once the person has begun, says so in a toast rather than a dialog over their work', async () => {
    await start('0.2.0');
    await act(() => s().setPreference('checkUpdates', { type: 'set', value: true }));
    const found: UpdateCheck = { type: 'available', version: '0.2.0', notes: null, date: null };
    const slow = () => {
      let answer!: () => void;
      vi.spyOn(backend().platform, 'checkUpdate').mockReturnValueOnce(new Promise((r) => (answer = () => r(found))));
      return { checking: s().checkUpdatesAtStart(), answer: () => answer() };
    };
    const toast = `Halid 0.2.0 is out · Help (${keyLabel('help.open')}) › Check for updates… installs it`;
    // A roll opened in Review while it looked: Enter accepts frames there.
    let check = slow();
    await act(() => s().openScan('cs', 15));
    check.answer();
    await act(() => check.checking);
    await settle();
    expect(dialog()).toBeNull();
    expect(s().toastMsg).toBe(toast);
    // Help opened on the page it started on.
    act(() => s().toast(''));
    check = slow();
    act(() => s().openHelp());
    check.answer();
    await act(() => check.checking);
    await settle();
    expect(dialog()).toBeNull();
    expect(s().toastMsg).toBe(toast);
    // Nothing done meanwhile: the dialog.
    await press('Escape');
    check = slow();
    check.answer();
    await act(() => check.checking);
    await settle();
    expect(dialog()?.textContent).toContain('Halid 0.2.0 is out');
  });

  it('Help checks now; the dialog installs only when asked', async () => {
    await start('0.2.0');
    await act(async () => runCommand('updates.check'));
    await settle();
    expect(recorded.updateChecks).toEqual([true]);
    await press('Escape');
    expect(dialog()).toBeNull();
    expect(recorded.installs).toEqual([]);
    await act(async () => runCommand('updates.check'));
    await settle();
    await press('Enter');
    expect(recorded.installs).toHaveLength(1);
  });

  it('shows the notes of the releases after the running one', async () => {
    const notes = [
      '## 0.3.0 (2026-12-01)',
      '',
      '- C',
      '',
      '## 0.2.0 (2026-11-02)',
      '',
      '- B',
      '',
      '## 0.1.0',
      '',
      '- A',
    ];
    await startSession(() => createMockBackend({ update: '0.3.0', version: '0.1.0', notes: notes.join('\n') }));
    render(<App />);
    await settle();
    await act(async () => runCommand('updates.check'));
    await settle();
    const versions = [...(dialog()?.querySelectorAll('[data-version]') ?? [])].map((v) =>
      v.getAttribute('data-version'),
    );
    expect(versions).toEqual(['0.3.0', '0.2.0']);
    expect(dialog()?.textContent).not.toContain('## ');
  });

  it('a build without the update key says so', async () => {
    await start();
    await act(async () => runCommand('updates.check'));
    await settle();
    expect(s().toastMsg).toBe('This build of Halid has no updates: it was built without the update key');
    expect(dialog()).toBeNull();
  });

  it('an update waits while an export is being written', async () => {
    await start('0.2.0');
    await act(() => s().openScan('cs', 15));
    await settle();
    await press('Ctrl+KeyE');
    await press('Enter');
    expect(d().exports.some((j) => j.state.type === 'running')).toBe(true);
    await act(async () => runCommand('updates.check'));
    await settle();
    expect(dialog()?.textContent).toContain('It can be installed once the export is written.');
    expect(screen.getByRole('button', { name: /Install and restart/ }).hasAttribute('disabled')).toBe(true);
    await act(() => s().installUpdate());
    expect(recorded.installs).toEqual([]);
    expect(s().toastMsg).toBe('After the export: Halid installs an update only when nothing is being written');
  });
});

describe('an install the app refused', () => {
  it('says why: an export started while it downloaded, or the install failed', async () => {
    await start('0.2.0');
    const install = vi.spyOn(backend().platform, 'installUpdate').mockRejectedValueOnce('exporting');
    await act(() => s().installUpdate());
    expect(s().toastMsg).toBe('After the export: Halid installs an update only when nothing is being written');
    install.mockRejectedValueOnce('the app is on a read-only volume');
    await act(() => s().installUpdate());
    expect(s().toastMsg).toBe('Couldn’t install the update: the app is on a read-only volume');
  });
});

describe('the first start’s welcome asks about new versions', () => {
  const welcome = () => document.querySelector('[data-component="WelcomeDialog"]');
  const answers = () =>
    [...(welcome()?.querySelectorAll('[role="radiogroup"][aria-label="New versions"] [role="radio"]') ?? [])].map(
      (r) => `${r.textContent} ${r.getAttribute('aria-checked')}`,
    );
  async function firstStart() {
    recorded.updateChecks.length = 0;
    await startSession(() => createMockBackend({ fresh: true, update: '0.2.0' }));
    render(<App />);
    await settle();
    expect(s().overlay).toBe('welcome');
  }
  const answer = async (name: string) => {
    act(() => screen.getByRole('radio', { name }).click());
    await settle();
  };

  it('with neither answer picked; no answer leaves it off', async () => {
    await firstStart();
    expect(answers()).toEqual(['Yes, tell me false', 'No, thanks false']);
    await press('Escape');
    expect(d().preferences?.checkUpdates).toBe(false);
    expect(recorded.updateChecks).toEqual([]);
  });

  it('yes turns it on, and Halid looks once the welcome closes', async () => {
    await firstStart();
    await answer('Yes, tell me');
    expect(answers()).toEqual(['Yes, tell me true', 'No, thanks false']);
    expect(d().preferences?.checkUpdates).toBe(true);
    expect(recorded.updateChecks).toEqual([]);
    await press('Escape');
    expect(recorded.updateChecks).toEqual([false]);
    expect(dialog()?.textContent).toContain('Halid 0.2.0 is out');
  });

  it('no keeps it off, and Halid doesn’t look', async () => {
    await firstStart();
    await answer('No, thanks');
    await press('Escape');
    expect(d().preferences?.checkUpdates).toBe(false);
    expect(recorded.updateChecks).toEqual([]);
  });

  it('opened again from Help, it shows the setting', async () => {
    await firstStart();
    await answer('Yes, tell me');
    await press('Escape');
    await press('Escape'); // the update it found, put off
    await act(async () => runCommand('welcome.open'));
    await settle();
    expect(answers()).toEqual(['Yes, tell me true', 'No, thanks false']);
  });
});
