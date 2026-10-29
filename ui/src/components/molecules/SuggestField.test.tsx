// The camera and lens fields (FR-LIB-06) on the rendered app and the mock:
// a new roll's start empty; focused, they offer the library's earlier ones,
// most recent first; typing narrows them; ↓ ↵ take one, Esc closes the
// list; and the lens field puts the lenses used with the camera first.
import { act, fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { d, press, s, settle } from '../../test/edit';

const offered = () =>
  [...document.querySelectorAll('[data-component="Suggestions"] [role="option"]')].map((o) => o.textContent);

async function type(field: HTMLInputElement, text: string) {
  fireEvent.change(field, { target: { value: text } });
  await settle();
}

describe('camera and lens suggestions', () => {
  it('at import: empty to start, the earlier ones offered, one taken with the keys', async () => {
    render(<App />);
    await settle();
    await act(async () => {
      s().goImport();
      s().impSet({ step: 'metadata' });
    });
    await settle();
    const camera = screen.getByRole('textbox', { name: 'Camera' }) as HTMLInputElement;
    expect([camera.value, s().imp.lens, s().imp.stock, s().imp.from]).toEqual(['', '', null, '']);
    act(() => camera.focus());
    await settle();
    expect(offered()).toEqual(['Leica M6', 'Nikon FM2', 'Hasselblad 500C/M', 'Rolleiflex 2.8F', 'Olympus OM-1']);
    await type(camera, 'o');
    expect(offered()).toEqual(['Nikon FM2', 'Rolleiflex 2.8F', 'Olympus OM-1']);
    // ↵ with none chosen is the field's; ↓ chooses, ↵ takes.
    await press('Enter');
    expect(s().imp.camera).toBe('o');
    await press('ArrowDown');
    await press('Enter');
    expect(s().imp.camera).toBe('Nikon FM2');
    expect(offered()).toEqual([]);
    // The lenses used with it first.
    const lens = screen.getByRole('textbox', { name: 'Lens' });
    act(() => lens.focus());
    await settle();
    expect(offered()[0]).toBe('Nikkor 50mm f/1.8');
    await press('Escape');
    expect(offered()).toEqual([]);
    expect(document.activeElement).toBe(lens);
  });

  it('on the roll page: a pick fills the field and the roll', async () => {
    s().openRoll('pt');
    render(<App />);
    await settle();
    const camera = screen.getByRole('textbox', { name: 'Camera' }) as HTMLInputElement;
    act(() => camera.focus());
    await type(camera, 'leic');
    expect(offered()).toEqual(['Leica M6']);
    await press('ArrowDown');
    await press('Enter');
    expect(camera.value).toBe('Leica M6');
    expect(d().rolls.pt.camera).toBe('Leica M6');
  });
});
