// What the library shows of each roll (FR-LIB-01, -11), on the rendered app and the mock backend.
import { act, render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { keyLabel } from '../../keys/describe';
import { useData } from '../../store/data';
import { press, settle } from '../../test/edit';

const row = (name: string) =>
  [...document.querySelectorAll('[data-component="LibraryRollRow"]')].find((r) => r.textContent?.includes(name))!;

describe('a roll in the library', () => {
  it('shows its pick as thumbnails, with its details and progress', async () => {
    render(<App />);
    await settle();
    const cs = row('CineStill 400D · Sep 2026');
    // The stock is in the name: the details don't say it again.
    expect(cs.textContent).toContain('CineStill 400D · Sep 202635mm · 5–9 Sep 2026 · 1 scan');
    expect(cs.textContent).toContain('14/35 accepted · 1 skipped');
    expect(cs.querySelectorAll('[data-component="Frame"]')).toHaveLength(36);
    // Offline: its cached thumbnails, and Locate….
    const tx = row('Tri-X · Jun 2026');
    expect(tx.textContent).toContain('OFFLINE');
    expect(tx.textContent).toContain('folder not found · cached thumbnails');
    expect(tx.querySelectorAll('[data-component="Frame"]')).toHaveLength(36);
  });

  it('names its keys as the key map has them, a key changed in Keys too', async () => {
    render(<App />);
    await settle();
    await press('Shift+KeyG');
    await press('KeyK'); // Tri-X, offline: Locate… says its key
    const locate = () =>
      [...row('Tri-X · Jun 2026').querySelectorAll('button')].find((b) => b.textContent?.startsWith('Locate'))!
        .textContent;
    expect(locate()).toBe(`Locate…${keyLabel('library.locate')}`);
    act(() =>
      useData.setState({
        keymap: [{ preset: 'letters', scope: 'library', command: 'library.locate', keys: ['Shift+O'] }],
      }),
    );
    expect(locate()).toBe(`Locate…${keyLabel('library.locate')}`);
    expect(locate()).toContain('O');
  });
});
