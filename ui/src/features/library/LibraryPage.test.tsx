// The library's top bar, its empty result and the full-size sleeve page, on the rendered app and the mock backend.
import { act, fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { press, s, settle } from '../../test/edit';

const count = () => document.querySelector('[data-component="TopBar"] .tabular-nums')?.textContent;

describe('the library', () => {
  it('counts its rolls, and says when a search or filter leaves some out', async () => {
    render(<App />);
    await settle();
    expect(count()).toBe('6 rolls · 168 frames');
    await act(async () => s().setSearch('tri-x'));
    await settle();
    expect(count()).toBe('1 of 6 rolls · 36 frames');
  });

  it('S steps through the sorts, and the header’s Sort menu shows the one in use', async () => {
    render(<App />);
    await settle();
    const sort = () => document.querySelector<HTMLSelectElement>('[data-part="sort"] select')!.value;
    expect([s().query.sort, sort()]).toEqual(['shot', 'shot']);
    await press('KeyS');
    await press('KeyS');
    expect([s().query.sort, sort()]).toEqual(['stock', 'stock']);
    fireEvent.change(document.querySelector('[data-part="sort"] select')!, { target: { value: 'name' } });
    await press('KeyS');
    expect(s().query.sort).toBe('shot');
  });

  it('each filter is a menu: choosing sets it, in the accent, and Clear counts it', async () => {
    render(<App />);
    await settle();
    await press('KeyF');
    const menu = (name: string) => screen.getByRole('combobox', { name });
    expect(['Process', 'Format', 'Status', 'Stock', 'Camera', 'Year'].map((f) => menu(f).tagName)).toEqual(
      Array(6).fill('SELECT'),
    );
    fireEvent.change(menu('Process'), { target: { value: 'bw' } });
    await settle();
    expect(s().query.filters.process).toBe('bw');
    expect(menu('Process').parentElement!.className).toContain('text-accent');
    expect(menu('Format').parentElement!.className).not.toContain('text-accent');
    expect(screen.getByRole('button', { name: /^Clear/ }).textContent).toBe('Clear1');
    fireEvent.change(menu('Process'), { target: { value: '' } });
    await settle();
    expect(s().query.filters.process).toBeNull();
  });

  it('with no roll matching, says what is filtering; Clear works for the search alone', async () => {
    render(<App />);
    await settle();
    await press('KeyF');
    const clear = () => screen.getByRole('button', { name: 'Clear' });
    expect(clear()).toHaveProperty('disabled', true);
    await act(async () => s().setSearch('zzz'));
    await settle();
    expect(screen.getByText('No rolls match')).toBeTruthy();
    expect(screen.getByText('“zzz”')).toBeTruthy();
    expect(clear()).toHaveProperty('disabled', false);
    fireEvent.click(clear());
    await settle();
    expect(s().query.search).toBe('');
  });

  it('Esc in the search leaves it, keeping the search, as in every text field (FR-KEY-05)', async () => {
    render(<App />);
    await settle();
    await press('Slash');
    const field = document.getElementById('lib-search') as HTMLInputElement;
    expect(document.activeElement).toBe(field);
    fireEvent.change(field, { target: { value: 'hp5' } });
    await settle();
    await press('Escape');
    expect(document.activeElement).not.toBe(field);
    expect(s().query.search).toBe('hp5');
    const sel = s().libSel;
    await press('KeyJ');
    expect(s().libSel).toBe(sel + 1);
  });

  it('a skipped frame is struck out on the strip’s edge and on its sleeve page, its picture not dimmed (#590)', async () => {
    render(<App />);
    await settle();
    // CineStill, the first roll: frame 3 is skipped.
    const row = () => document.querySelector('[data-roll-row="0"]')!;
    const edge = () => [...row().querySelectorAll('[data-component="EdgePrint"] > div')];
    expect(edge()[2].textContent).toBe('3SKIPPED');
    expect(edge()[1].textContent).toBe('22A');
    expect(edge().filter((e) => e.textContent?.includes('SKIPPED'))).toHaveLength(1);
    expect([...row().querySelectorAll('s')].map((e) => e.textContent)).toEqual(['3']);
    expect([...row().querySelectorAll('img')].filter((i) => i.style.opacity)).toEqual([]);
    await press('Space');
    const sleeve = document.getElementById('sleeve-page')!;
    expect(sleeve.textContent!.match(/SKIPPED/g)).toHaveLength(1);
    expect(sleeve.textContent).toContain('3SKIPPED');
    expect([...sleeve.querySelectorAll('s')].map((e) => e.textContent)).toEqual(['3']);
  });

  it('a sleeve says its roll’s place in the day, whatever the search leaves out (FR-LIB-08, #592)', async () => {
    render(<App />);
    await settle();
    // Harbour is the second of two HP5 rolls shot 3 Jul 2026; the search leaves the first out.
    await act(async () => s().setSearch('harbour'));
    await press('KeyV');
    await settle();
    const caption = document.querySelector('[data-component="SleevePage"] [title^="Roll"]');
    expect(caption?.textContent).toBe('3 Jul 2026 · 2 of 2');
  });

  it('opens the sleeve page as a dialog: focus on the page, Esc closes it', async () => {
    render(<App />);
    await settle();
    await press('Space');
    expect(document.activeElement?.id).toBe('sleeve-page');
    expect(document.querySelector('[data-component="SleeveOverlay"]')).toBeTruthy();
    await press('Escape');
    expect([s().sleeveOpen, s().screen]).toEqual([null, 'library']);
    expect(document.querySelector('[data-component="SleeveOverlay"]')).toBeNull();
  });
});

describe('a frame on the selected strip, from the keyboard (#591)', () => {
  const marked = () =>
    [...document.querySelectorAll('[data-roll-row][aria-current] [data-component="EdgePrint"] span.text-accent')].map(
      (el) => el.textContent,
    );

  it('h and l mark it, as Review marks its frame, and o opens Review there', async () => {
    render(<App />);
    await settle();
    expect(marked()).toEqual([]);
    // Unmarked, either key marks the first frame.
    await press('KeyH');
    expect(marked()).toEqual(['▲ 1']);
    await press('KeyL');
    await press('ArrowRight');
    await press('KeyL');
    await press('KeyH');
    expect(marked()).toEqual(['▲ 3']);
    const roll = s().libFrame?.roll;
    await press('KeyO');
    expect([s().screen, s().rollId, s().active]).toEqual(['scan', roll, 2]);
    // Opening the scan used it up: o opens where the roll was left again.
    expect(s().libFrame).toBeNull();
  });

  it('is the selected roll’s only: another roll has none, and o opens it where it was left', async () => {
    render(<App />);
    await settle();
    await press('KeyJ');
    await press('KeyL');
    await press('KeyK');
    expect(marked()).toEqual([]);
    await press('KeyJ');
    expect(marked()).toEqual(['▲ 1']);
    await press('KeyK');
    await press('KeyO');
    // CineStill was left on frame 16.
    expect([s().screen, s().rollId, s().active]).toEqual(['scan', 'cs', 15]);
  });
});
