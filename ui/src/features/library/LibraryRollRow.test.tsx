// What the library shows of each roll (FR-LIB-01, -11), on the rendered app and the mock backend.
import { act, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { moveAway, plugIn } from '../../backend/mock';
import { keyLabel } from '../../keys/describe';
import { useData } from '../../store/data';
import { d, press, s, settle } from '../../test/edit';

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
    // Offline with Gold 200, on a drive not connected: its cached thumbnails, and the drive said once above the list.
    const tx = row('Tri-X · Jun 2026');
    expect(tx.textContent).toContain('OFFLINEon ARCHIVE-02');
    expect(tx.querySelectorAll('[data-component="Frame"]')).toHaveLength(36);
    expect(row('Gold 200 · May 2026').textContent).toContain('OFFLINEon ARCHIVE-02');
    expect(screen.getAllByText('DRIVE NOT CONNECTED')).toHaveLength(1);
    expect(screen.getByText('2 rolls show cached thumbnails. Connect it to edit and export them.')).toBeTruthy();
    expect(screen.getAllByRole('button', { name: 'Locate…' })).toHaveLength(1);
  });

  it('a folder gone alone is its row’s to say, with a Locate… of its own', async () => {
    render(<App />);
    await settle();
    plugIn('/Volumes/ARCHIVE-02');
    moveAway('/Volumes/ARCHIVE-02/2026/gold-may');
    await act(async () => void window.dispatchEvent(new Event('focus')));
    await settle();
    expect(row('Tri-X · Jun 2026').textContent).not.toContain('OFFLINE');
    expect(row('Gold 200 · May 2026').textContent).toContain('OFFLINEfolder not found · cached thumbnailsLocate…');
    expect(screen.queryByText('DRIVE NOT CONNECTED')).toBeNull();
  });

  it('names its keys as the key map has them, a key changed in Keys too', async () => {
    render(<App />);
    await settle();
    plugIn('/Volumes/ARCHIVE-02');
    moveAway('/Volumes/ARCHIVE-02/2026/gold-may');
    await act(async () => void window.dispatchEvent(new Event('focus')));
    await settle();
    await press('Shift+KeyG'); // Gold 200, its folder gone alone: Locate… says its key
    const locate = () =>
      [...row('Gold 200 · May 2026').querySelectorAll('button')].find((b) => b.textContent?.startsWith('Locate'))!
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

describe('the focused roll is the selected roll', () => {
  const rows = () => [...document.querySelectorAll<HTMLElement>('[data-component="LibraryRollRow"]')];
  const name = (i: number) => rows()[i].querySelector('button')!;

  it('focusing a roll’s name selects it, and j and k take the focus along', async () => {
    render(<App />);
    await settle();
    expect(s().libSel).toBe(0);
    act(() => name(2).focus());
    expect(s().libSel).toBe(2);
    expect(rows()[2].getAttribute('aria-current')).toBe('true');
    await press('KeyJ');
    expect(s().libSel).toBe(3);
    expect(document.activeElement).toBe(name(3));
    await press('KeyK');
    await press('KeyK');
    expect(document.activeElement).toBe(name(1));
    // ↵ opens the roll that's focused and selected.
    const chosen = name(1).title;
    await press('Enter');
    expect([s().screen, d().rolls[s().rollId!].name]).toEqual(['roll', chosen]);
  });

  it('leaves the focus where it is when it isn’t on a roll', async () => {
    render(<App />);
    await settle();
    const before = document.activeElement;
    await press('KeyJ');
    expect(s().libSel).toBe(1);
    expect(document.activeElement).toBe(before);
  });
});
