// Opt-in updates (NFR-DIST-02) on the rendered app and the mock.
import { act, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { backend } from '../../backend';
import { App } from '../../App';
import { createMockBackend, recorded } from '../../backend/mock';
import { runCommand } from '../../commands';
import { startSession } from '../../store/session';
import { stopWatchingForUpdates, watchForUpdates } from '../../store/updates';
import { d, press, s, settle } from '../../test/edit';

const dialog = () => document.querySelector('[data-component="UpdateDialog"]');
const toast = () => document.querySelector('[data-component="UpdateToast"]');

async function start(update?: string, keyless = false) {
  recorded.updateChecks.length = 0;
  recorded.downloads.length = 0;
  recorded.installs.length = 0;
  await startSession(() => createMockBackend({ update, keyless }));
  render(<App />);
  await settle();
}

describe('updates', () => {
  it('make no request while Check for updates is off', async () => {
    await start('0.2.0');
    expect(d().preferences?.checkUpdates).toBe(false);
    expect(recorded.updateChecks).toEqual([]);
    // On, it looks: at most once a day, the app's to say.
    await act(() => s().setPreference('checkUpdates', { type: 'set', value: true }));
    await act(() => s().lookForUpdates());
    await settle();
    expect(recorded.updateChecks).toEqual([false]);
    expect(recorded.downloads).toHaveLength(1);
    expect(toast()?.textContent).toContain('Halid 0.2.0 is ready');
    expect(dialog()).toBeNull();
  });

  it('looks at start, then every hour while Halid is open', () => {
    vi.useFakeTimers();
    try {
      const look = vi.fn(async () => {});
      watchForUpdates(look);
      expect(look).toHaveBeenCalledTimes(1);
      vi.advanceTimersByTime(60 * 60 * 1000);
      expect(look).toHaveBeenCalledTimes(2);
      stopWatchingForUpdates();
      vi.advanceTimersByTime(60 * 60 * 1000);
      expect(look).toHaveBeenCalledTimes(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it('tells a release downloaded in a toast over the work, which keeps its keys', async () => {
    await start('0.2.0');
    await act(() => s().setPreference('checkUpdates', { type: 'set', value: true }));
    await act(() => s().openScan('cs', 15));
    await settle();
    await act(() => s().lookForUpdates());
    await settle();
    expect(toast()?.textContent).toContain('Halid 0.2.0 is ready');
    // Enter is Review's: it accepts frame 16, and installs nothing.
    await press('Enter');
    expect(d().frames[d().open!.frameIds[15]].edit.state).toBe('accepted');
    expect(recorded.installs).toEqual([]);
    expect(toast()).not.toBeNull();
    // What's new: the dialog with the notes, in the toast's place.
    await act(async () => screen.getByRole('button', { name: 'What’s new' }).click());
    await settle();
    expect(dialog()?.textContent).toContain("What's new in 0.2.0.");
    expect(toast()).toBeNull();
    await press('Escape');
    // Later: it goes until the next look finds it.
    await act(() => s().lookForUpdates());
    await settle();
    await act(async () => screen.getByRole('button', { name: 'Later' }).click());
    expect(toast()).toBeNull();
    await act(() => s().lookForUpdates());
    await settle();
    await act(async () => screen.getByRole('button', { name: /Install and restart/ }).click());
    expect(recorded.installs).toHaveLength(1);
  });

  it('a download that fails says so, and shows no toast', async () => {
    await start('0.2.0');
    await act(() => s().setPreference('checkUpdates', { type: 'set', value: true }));
    vi.spyOn(backend().platform, 'downloadUpdate').mockRejectedValueOnce('the network is down');
    await act(() => s().lookForUpdates());
    await settle();
    expect(s().status).toBe('Couldn’t download Halid 0.2.0: the network is down');
    expect(toast()).toBeNull();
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
    await start(undefined, true);
    await act(async () => runCommand('updates.check'));
    await settle();
    expect(s().status).toBe('This build of Halid has no updates: it was built without the update key');
    expect(dialog()).toBeNull();
  });

  it('an update waits while an export is being written', async () => {
    await start('0.2.0');
    await act(() => s().openScan('cs', 15));
    await settle();
    await press('Ctrl+KeyE');
    await press('Enter');
    expect(d().exports.some((j) => j.state.type === 'running')).toBe(true);
    // The toast waits too.
    await act(() => s().setPreference('checkUpdates', { type: 'set', value: true }));
    await act(() => s().lookForUpdates());
    await settle();
    expect(toast()?.textContent).toContain('It can be installed once the export is written.');
    expect(toast()?.querySelector('button:disabled')?.textContent).toBe('Install and restart');
    await act(async () => runCommand('updates.check'));
    await settle();
    expect(dialog()?.textContent).toContain('It can be installed once the export is written.');
    expect(screen.getByRole('button', { name: /Install and restart/ }).hasAttribute('disabled')).toBe(true);
    await act(() => s().installUpdate());
    expect(recorded.installs).toEqual([]);
    expect(s().status).toBe('After the export: Halid installs an update only when nothing is being written');
  });
});

describe('an install the app refused', () => {
  it('says why: an export started while it downloaded, or the install failed', async () => {
    await start('0.2.0');
    const install = vi.spyOn(backend().platform, 'installUpdate').mockRejectedValueOnce('exporting');
    await act(() => s().installUpdate());
    expect(s().status).toBe('After the export: Halid installs an update only when nothing is being written');
    install.mockRejectedValueOnce('the app is on a read-only volume');
    await act(() => s().installUpdate());
    expect(s().status).toBe('Couldn’t install the update: the app is on a read-only volume');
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
    await settle();
    expect(recorded.updateChecks).toEqual([false]);
    expect(toast()?.textContent).toContain('Halid 0.2.0 is ready');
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
    await act(async () => runCommand('welcome.open'));
    await settle();
    expect(answers()).toEqual(['Yes, tell me true', 'No, thanks false']);
  });
});

describe('a build without the update key asks nothing about updates', () => {
  const prefs = () => document.querySelector('[data-component="PreferencesSheet"]')?.textContent ?? '';
  const newVersions = () => document.querySelector('[role="radiogroup"][aria-label="New versions"]');

  it('its welcome leaves out New versions', async () => {
    await startSession(() => createMockBackend({ fresh: true, keyless: true }));
    render(<App />);
    await settle();
    expect(s().overlay).toBe('welcome');
    expect(newVersions()).toBeNull();
  });

  it.each([
    ['its Preferences leave out Updates', true],
    ['a build with the key shows them', false],
  ])('%s', async (_, keyless) => {
    await start(undefined, keyless);
    await act(async () => runCommand('prefs.open'));
    await settle();
    expect(prefs()).toContain('DISPLAY & PREVIEW');
    expect(prefs().includes('Check for updates')).toBe(!keyless);
  });
});
