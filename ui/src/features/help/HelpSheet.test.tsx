// Help (§6.13) on the rendered app and the mock backend.
import { act, fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { createMockBackend, recorded } from '../../backend/mock';
import { ISSUES_NEW } from '../../domain/help';
import { useData } from '../../store/data';
import { startSession } from '../../store/session';
import { d, press, s, settle } from '../../test/edit';

const text = (component: string) => document.querySelector(`[data-component="${component}"]`)?.textContent ?? '';

async function library() {
  render(<App />);
  await settle();
}

/** Help's entry by its label, chosen with the keys. */
async function choose(label: string) {
  for (
    let i = 0;
    i < 8 &&
    !document.querySelector('[data-component="HelpSheet"] [aria-current="true"]')?.textContent?.includes(label);
    i++
  )
    await press('ArrowDown');
}

describe('Help', () => {
  it('F1 opens it with the version; ↵ opens the guide, Esc goes back to Help, then closes it', async () => {
    await library();
    await press('F1');
    expect(s().overlay).toBe('help');
    expect(text('HelpSheet')).toContain('mock · browser');
    await choose('Flat-field guide');
    await press('Enter');
    expect(s().overlay).toBe('guide');
    expect(text('FlatFieldGuide')).toContain('just below clipping');
    await press('Escape');
    expect(s().overlay).toBe('help');
    await press('Escape');
    expect(s().overlay).toBeNull();
  });

  it('names its keys in its footer, as the key map has them', async () => {
    useData.setState({ keymap: [{ preset: 'letters', scope: 'dialog.help', command: 'help.next', keys: ['N'] }] });
    await library();
    await press('F1');
    expect(text('HelpSheet')).toContain('↑ N choose · ↵ open · Esc close');
  });

  it('shows the licences the app is bundled with', async () => {
    await library();
    await press('F1');
    await choose('Licences');
    await press('Enter');
    expect(s().overlay).toBe('licences');
    await settle();
    expect(text('LicencesDialog')).toContain('Third-party notices');
  });

  it('reports a problem: the issue tracker’s new-issue page, with the diagnostics, and nothing else', async () => {
    await library();
    recorded.opened.length = 0;
    await press('F1');
    await choose('Report a problem');
    await press('Enter');
    await settle();
    expect(recorded.opened).toHaveLength(1);
    const url = new URL(recorded.opened[0]);
    expect(`${url.origin}${url.pathname}`).toBe(ISSUES_NEW);
    expect(url.searchParams.get('body')).toContain('Halid mock on browser');
  });

  it('the NO FLAT-FIELD badge opens the guide, by click and by key, and it goes back', async () => {
    await s().openScan('cs', 0);
    await library();
    const badge = document.querySelector<HTMLButtonElement>('[data-part="no-flat"]')!;
    fireEvent.click(badge);
    await settle();
    expect(s().overlay).toBe('guide');
    await press('Escape');
    expect(s().overlay).toBeNull();
    expect(s().screen).toBe('scan');
    badge.focus();
    await press('Enter');
    expect(s().overlay).toBe('guide');
  });

  it('the import’s no-flat notice opens the guide, by click and by key', async () => {
    await library();
    await act(async () => {
      s().goImport();
      s().impSet({ step: 'setup' });
      await s().changeImport({ flat: 'none' });
    });
    await settle();
    const link = screen.getByRole('button', { name: 'How to shoot one' });
    fireEvent.click(link);
    await settle();
    expect(s().overlay).toBe('guide');
    await press('Escape');
    expect(s().screen).toBe('import');
    link.focus();
    await press('Enter');
    expect(s().overlay).toBe('guide');
  });
});

describe('the welcome', () => {
  it('shows once on a first start, and Help opens it again', async () => {
    await startSession(() => createMockBackend({ fresh: true }));
    await library();
    expect(s().overlay).toBe('welcome');
    expect(text('WelcomeDialog')).toContain('never moves, renames or changes a RAW file');
    expect(d().preferences!.welcomeSeen).toBe(true);
    await press('Escape');
    expect(s().overlay).toBeNull();
    // Seen, it doesn't come back; Help opens it.
    s().welcomeIfFirst('mock');
    expect(s().overlay).toBeNull();
    await press('F1');
    await choose('Welcome');
    await press('Enter');
    expect(s().overlay).toBe('welcome');
  });

  it('isn’t shown to a library that has rolls', async () => {
    await library();
    expect(s().overlay).toBeNull();
  });

  it('offers the key preset with its keys', async () => {
    await startSession(() => createMockBackend({ fresh: true }));
    await library();
    const caps = () =>
      [...document.querySelectorAll('[data-component="WelcomeDialog"] [data-component="StepKey"]')].map(
        (c) => c.textContent,
      );
    // As Edit's Lab tab lays them out: D, K, S, then C, M, Y, each + over −.
    expect(caps()).toEqual(['+W', '−S', '+E', '−D', '+R', '−F', '+U', '−J', '+I', '−K', '+O', '−L']);
    fireEvent.click(screen.getByRole('button', { name: 'Numpad' }));
    await settle();
    expect(d().preferences!.keys).toBe('numpad');
    expect(caps().slice(0, 2)).toEqual(['+7', '−4']);
  });
});
