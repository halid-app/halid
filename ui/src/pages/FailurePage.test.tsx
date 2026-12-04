// While a failure takes the window (NFR-REL-03), only its own commands run.
import { act, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { App } from '../App';
import { recorded, requestQuit } from '../backend/mock';
import { isEnabled, runCommand } from '../commands';
import { ErrorBoundary } from '../features/app/ErrorBoundary';
import { useApp } from '../store/app';
import { d, press, s, settle } from '../test/edit';
import { FailurePage } from './FailurePage';

const page = () => document.querySelector('[data-component="FailurePage"]')!;
const buttons = () => [...page().querySelectorAll('button')].map((b) => b.textContent);

/** Review of the CineStill roll, then a failure drawing it. */
async function failInReview() {
  await s().openScan('cs', 15);
  render(<App />);
  await settle();
  act(() => s().fail({ kind: 'crashed', message: 'Cannot read properties of undefined' }));
  expect(page()).not.toBeNull();
}

/** A page that can't be drawn: the import's, once it opens. */
function Breaks() {
  if (useApp((st) => st.screen === 'import' && !st.failure)) throw new Error('boom');
  return null;
}

/** The library, then an error drawing the next page, as main.tsx mounts the app. */
async function crashOnImport() {
  render(
    <ErrorBoundary onError={(m) => s().fail({ kind: 'crashed', message: m })} fallback={() => 'fallback'}>
      <App />
      <Breaks />
    </ErrorBoundary>,
  );
  await settle();
  vi.spyOn(console, 'error').mockImplementation(() => {});
  act(() => s().goImport());
  await settle();
}

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe('the failure page', () => {
  it('leaves the page under it alone: its keys, menu items and Copy do nothing', async () => {
    await failInReview();
    await press('KeyZ'); // Edit
    await press('F1'); // Help
    expect([s().screen, s().overlay]).toEqual(['scan', null]);
    // The native menu runs commands by name (FR-HELP-03).
    expect(runCommand('shortcuts.toggle')).toBe(false);
    expect(s().overlay).toBeNull();
    // Copy is the browser's: the error can be selected and copied (NFR-PLAT-02).
    const copy = new Event('copy', { cancelable: true });
    window.dispatchEvent(copy);
    await settle();
    expect(copy.defaultPrevented).toBe(false);
    expect(d().clipboard).toBeFalsy();
  });

  it('quits at once, stopping the exports, as it has no room to ask', async () => {
    vi.useFakeTimers();
    await s().openScan('cs', 15);
    render(<App />);
    await settle();
    await press('Ctrl+KeyE');
    await press('KeyA');
    expect(d().exports.map((j) => j.state.type)).toEqual(['running']);
    act(() => s().fail({ kind: 'crashed', message: 'boom' }));
    const before = recorded.quits.length;
    // The window closed, or the macOS menu's Quit, while it exports.
    act(() => requestQuit());
    await settle();
    expect(s().overlay).toBeNull();
    expect(d().exports.map((j) => j.state.type)).toEqual(['cancelled']);
    expect(recorded.quits.length).toBe(before + 1);
    // Ctrl Q, where there's no menu bar.
    await press('Ctrl+KeyQ');
    expect(recorded.quits.length).toBe(before + 2);
  });

  it('draws a crash as the failure page, every way on a button with its key', async () => {
    await crashOnImport();
    expect(page().textContent).toContain('Halid couldn’t show this page');
    expect(page().textContent).toContain('Reload to go on from the library');
    expect(buttons()).toEqual(['Reload↵', 'QuitCtrl Q', 'Copy diagnosticsC', 'Report a problem…R']);
    expect(isEnabled('app.reload')).toBe(true);
    // The page under it takes no key, and the menu runs only the page's commands.
    await press('KeyJ');
    expect(runCommand('shortcuts.toggle')).toBe(false);
    const writeText = vi.fn<(text: string) => Promise<void>>(async () => {});
    Object.assign(navigator, { clipboard: { writeText } });
    await press('KeyC');
    await settle();
    expect(writeText).toHaveBeenCalledOnce();
    expect(page().textContent).toContain('Diagnostics copied — paste them into your report');
    await press('KeyR');
    await settle();
    expect(recorded.opened.at(-1)).toMatch(/^https:\/\/github\.com\/halid-app\/halid\/issues\/new/);
  });

  it('offers no reload when the engine stopped', async () => {
    render(<App />);
    await settle();
    act(() => s().fail({ kind: 'stopped' }));
    expect(buttons()).toEqual(['QuitCtrl Q', 'Copy diagnosticsC', 'Report a problem…R']);
    expect(isEnabled('app.reload')).toBe(false);
  });

  it('says what becomes of the exports when the engine stops, and drops the page’s last message (#587)', async () => {
    vi.useFakeTimers();
    await s().openScan('cs', 15);
    render(<App />);
    await settle();
    await press('Ctrl+KeyE');
    await press('KeyA');
    await press('Ctrl+KeyE');
    await press('KeyA');
    expect(d().exports.map((j) => j.state.type)).toEqual(['running', 'waiting']);
    expect(s().toastMsg).toMatch(/^Queued/);
    act(() => s().fail({ kind: 'stopped' }));
    const said = [...page().querySelectorAll('[data-part="exports"]')].map((p) => p.textContent);
    expect(said[0]).toMatch(
      /^The export of CineStill 400D · Sep 2026 · Scan 1 had written 0 of \d+ frames when Halid stopped\. It goes on until you quit/,
    );
    expect(said[1]).toBe('1 waiting export won’t start: export it again.');
    expect(page().querySelector('[data-part="message"]')?.textContent).toBe('');
  });

  it('says which of its files the start couldn’t read, and what to do', async () => {
    const file = '/Users/me/Library/Application Support/halid/config/preferences.json';
    const { container, rerender } = render(
      <FailurePage
        failure={{
          kind: 'notStarted',
          why: { type: 'notStarted', problem: { type: 'newer', file, found: 99, supported: 2 } },
        }}
      />,
    );
    expect(container.textContent).toContain('Halid couldn’t start');
    expect(container.textContent).toContain(
      'preferences.json was saved by a newer version of Halid, and this one can’t read it. Nothing was changed: install the latest version to go on.',
    );
    expect(container.textContent).toContain(file);
    // No dispatcher listens here: the buttons show no keys.
    expect(screen.getAllByRole('button').map((b) => b.textContent)).toEqual([
      'Quit',
      'Copy diagnostics',
      'Report a problem…',
    ]);
    const before = recorded.quits.length;
    screen.getByRole('button', { name: 'Quit' }).click();
    await settle();
    expect(recorded.quits.length).toBe(before + 1);
    rerender(
      <FailurePage failure={{ kind: 'notStarted', why: { type: 'notStarted', problem: { type: 'damaged', file } } }} />,
    );
    expect(container.textContent).toContain('To start without it, move it out of its folder.');
  });

  it('says another copy has the library open, with nothing to copy', () => {
    const { container } = render(<FailurePage failure={{ kind: 'notStarted', why: { type: 'alreadyOpen' } }} />);
    expect(container.textContent).toContain('Halid is already open');
    expect(container.textContent).toContain('quit this one, and go on in the other');
    expect(container.querySelector('[data-component="CopyableText"]')).toBeNull();
  });
});
