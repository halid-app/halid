// Edit's filmstrip (FR-LAB-01): the roll under the picture, a click to go to a frame, V to hide and show it.
import { fireEvent } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { preferences } from '../../store/data';
import { d, openEdit, press, s, settle } from '../../test/edit';

const strip = () => document.querySelector('[data-component="EditFilmstrip"]');
const thumbs = () => [...strip()!.querySelectorAll<HTMLElement>('[data-component="StripFrame"]')];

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
