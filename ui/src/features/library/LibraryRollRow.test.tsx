// What the library shows of each roll (FR-LIB-01, -11), on the rendered app and the mock backend.
import { act, render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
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
    // Offline: its cached thumbnails, and Locate….
    const tx = row('Tri-X · Jun 2026');
    expect(tx.textContent).toContain('OFFLINE');
    expect(tx.textContent).toContain('folder not found · cached thumbnails');
    expect(tx.querySelectorAll('[data-component="Frame"]')).toHaveLength(36);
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
    await press('KeyJ');
    expect(s().libSel).toBe(1);
    expect(document.activeElement).toBe(document.body);
  });
});
