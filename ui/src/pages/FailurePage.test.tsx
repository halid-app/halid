// While a failure takes the window (NFR-REL-03), nothing acts on the page
// under it: only its own commands run, Quit, Copy diagnostics and Report a
// problem, from its buttons, keys and menus alike.
import { act, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { App } from '../App';
import { recorded, requestQuit } from '../backend/mock';
import { runCommand } from '../commands';
import { d, press, s, settle } from '../test/edit';
import { FailurePage } from './FailurePage';

/** Review of the CineStill roll, then a failure drawing it. */
async function failInReview() {
  await s().openScan('cs', 15);
  render(<App />);
  await settle();
  act(() => s().fail({ kind: 'crashed', message: 'Cannot read properties of undefined' }));
  expect(document.querySelector('[data-component="FailurePage"]')).not.toBeNull();
}

afterEach(() => vi.useRealTimers());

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

  it('says which of its files the start couldn’t read, and what to do', () => {
    const file = '/Users/me/Library/Application Support/halid/config/preferences.json';
    const quit = vi.fn();
    const { container, rerender } = render(
      <FailurePage
        failure={{
          kind: 'notStarted',
          why: { type: 'notStarted', problem: { type: 'newer', file, found: 99, supported: 2 } },
        }}
        quit={quit}
        copyDiagnostics={() => {}}
      />,
    );
    expect(container.textContent).toContain('Halid couldn’t start');
    expect(container.textContent).toContain(
      'preferences.json was saved by a newer version of Halid, and this one can’t read it. Nothing was changed: install the latest version to go on.',
    );
    expect(container.textContent).toContain(file);
    screen.getByRole('button', { name: 'Quit' }).click();
    expect(quit).toHaveBeenCalledOnce();
    screen.getByRole('button', { name: 'Copy diagnostics' });
    rerender(
      <FailurePage failure={{ kind: 'notStarted', why: { type: 'notStarted', problem: { type: 'damaged', file } } }} />,
    );
    expect(container.textContent).toContain('To start without it, move it out of its folder.');
  });

  it('says another copy has the library open, with nothing to copy', () => {
    const { container } = render(
      <FailurePage failure={{ kind: 'notStarted', why: { type: 'alreadyOpen' } }} quit={() => {}} />,
    );
    expect(container.textContent).toContain('Halid is already open');
    expect(container.textContent).toContain('quit this one, and go on in the other');
    expect(container.querySelector('[data-component="CopyableText"]')).toBeNull();
  });

  it('still copies the diagnostics and reports a problem', async () => {
    await failInReview();
    const writeText = vi.fn<(text: string) => Promise<void>>(async () => {});
    Object.assign(navigator, { clipboard: { writeText } });
    expect(runCommand('app.copyDiagnostics')).toBe(true);
    await settle();
    expect(writeText).toHaveBeenCalledOnce();
    expect(runCommand('help.report')).toBe(true);
    await settle();
    expect(recorded.opened.at(-1)).toMatch(/^https:\/\/github\.com\/halid-app\/halid\/issues\/new/);
  });
});
