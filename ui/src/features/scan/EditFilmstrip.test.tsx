// Edit's filmstrip (FR-LAB-01): the roll under the picture, a click to go to a frame, V to hide and show it.
import { act, fireEvent } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { preferences } from '../../store/data';
import { d, openEdit, press, s, settle } from '../../test/edit';

const strip = () => document.querySelector('[data-component="EditFilmstrip"]');
const thumbs = () => [...strip()!.querySelectorAll<HTMLElement>('[data-component="StripFrame"]')];
const edges = () => [...strip()!.querySelectorAll<HTMLElement>('[data-component="EdgePrint"] > div')];

/** A window this many CSS pixels high. */
const windowHeight = (h: number) =>
  act(() => {
    Object.defineProperty(window, 'innerHeight', { value: h, configurable: true });
    window.dispatchEvent(new Event('resize'));
  });

describe('the filmstrip', () => {
  it('shows the whole roll under the picture, the active frame marked on the edge', async () => {
    await openEdit('Lab');
    expect(thumbs()).toHaveLength(d().open!.frameIds.length);
    expect(strip()!.textContent).toContain('▲ 16');
  });

  it('goes to a frame clicked', async () => {
    await openEdit('Lab');
    fireEvent.click(thumbs()[3]);
    await settle();
    expect(s().active).toBe(3);
    expect(strip()!.textContent).toContain('▲ 4');
  });

  it('strikes out a skipped frame’s number, and says SKIPPED where its thumbnail has room', async () => {
    await openEdit('Lab', 2);
    const skipped = () => edges()[2];
    expect(skipped().querySelector('s')?.textContent).toBe('3');
    expect(skipped().textContent).toBe('▲ 3SKIPPED');
    const tall = window.innerHeight;
    await windowHeight(500);
    expect(skipped().textContent).toBe('▲ 3');
    await windowHeight(tall);
  });

  it('V hides it and shows it again, kept as a preference', async () => {
    await openEdit('Lab');
    await press('KeyV');
    expect(strip()).toBeNull();
    expect(preferences(d()).editFilmstrip).toBe(false);
    expect(s().toastMsg).toBe('Filmstrip hidden · V shows it');
    await press('KeyV');
    expect(strip()).not.toBeNull();
    expect(preferences(d()).editFilmstrip).toBe(true);
  });
});
