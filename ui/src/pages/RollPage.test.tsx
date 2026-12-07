// The roll page by keyboard (FR-LIB-13, FR-VER-01 to -04), on the mock backend.
import { act, fireEvent, render } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { App } from '../App';
import { d, focused, press, s, settle } from '../test/edit';

const variants = (scan: string) =>
  Object.values(d().rolls)
    .flatMap((r) => r.scans)
    .find((e) => e.id === scan)!
    .summary!.variants.map((v) => v.name);
const dialog = () => document.querySelector('[data-component="Dialog"]')?.textContent ?? '';

/** Portra's roll page: Scan 2 (neutral, warm) and Scan 1 (default). */
async function portra() {
  render(<App />);
  await settle();
  await press('KeyJ');
  await press('Enter');
  expect(s().screen).toBe('roll');
}

describe('the roll page', () => {
  it('shows the selected variant’s conversion settings, and its keys change them', async () => {
    await portra();
    const section = () => document.querySelector('[data-component="RollConversion"]')?.textContent ?? '';
    // It names the variant it changes, and that it changes all its frames.
    expect(section()).toContain('CONVERSION · SCAN 2 · NEUTRAL · ALL 36 FRAMES');
    expect(section()).toContain('E-6 · not supported yet');
    expect(section()).not.toContain('B&W made from');
    // Process: ↑ to B&W, and the B&W source shows with what it does.
    act(() => (document.querySelector('[data-ctl="process"]') as HTMLElement).focus());
    await press('ArrowUp');
    expect(d().rollVariant?.meta.filmType).toBe('bw');
    expect(section()).toContain('B&W made from');
    expect(section()).toContain('All three camera channels, weighted like the eye — the most natural grey.');
    // E-6 is shown, not offered.
    fireEvent.click(document.querySelector('[data-ctl="process"] button[aria-disabled="true"]')!);
    expect(s().toastMsg).toBe('E-6 slide film is not supported yet');
    expect(d().rollVariant?.meta.filmType).toBe('bw');
    // Another variant shows its own.
    await press('Escape');
    await press('KeyJ'); // warm
    expect(d().rollVariant?.meta.name).toBe('warm');
    expect(section()).toContain('CONVERSION · SCAN 2 · WARM · ALL 36 FRAMES');
    expect(section()).not.toContain('B&W made from');
  });

  it('j k bring the variant they select into sight; the page opens at its top', async () => {
    const shown = vi.spyOn(Element.prototype, 'scrollIntoView');
    await portra();
    expect(shown).not.toHaveBeenCalled();
    await press('KeyJ'); // warm
    expect(shown).toHaveBeenCalledOnce();
    expect((shown.mock.contexts[0] as Element).textContent).toContain('warm');
    shown.mockRestore();
  });

  it('a stock of another process reaches the variant on show, and says how many moved (FR-LIB-13)', async () => {
    await portra();
    const { id, name, process, iso } = d().catalog.stocks.find((c) => c.process === 'bw')!;
    await act(async () => s().setRoll('pt', { stock: { id, name, process, iso } }));
    await settle();
    expect(d().rollVariant?.meta.filmType).toBe('bw');
    expect(document.querySelector('[data-component="RollConversion"]')?.textContent).toContain('B&W made from');
    expect(s().toastMsg).toBe('3 variants now convert as B&W');
  });

  it('Format is one Tab stop: its keys change it, and the reply says what that did', async () => {
    await portra();
    const format = document.querySelector<HTMLElement>('[data-ctl="rollFormat"]')!;
    expect(format.tabIndex).toBe(0);
    expect([...format.querySelectorAll('button')].every((b) => b.tabIndex === -1)).toBe(true);
    act(() => format.focus());
    await press('ArrowUp');
    await settle();
    expect(d().rolls.pt.format).toBe('half-frame');
    expect(s().toastMsg).toBe(
      'Every frame now renders at the new aspect — the crops are kept, so the old format brings them back',
    );
  });

  it('the hint line follows the focused element, and C goes into Conversion', async () => {
    await portra();
    const hints = () => document.querySelector('[data-component="KeyHintLine"]')?.textContent ?? '';
    expect(hints()).toContain('scan / variant');
    await press('KeyC');
    expect(document.activeElement?.getAttribute('data-ctl')).toBe('process');
    expect(hints()).toContain('change');
    expect(hints()).not.toContain('stock list');
    await press('Escape');
    expect(hints()).toContain('scan / variant');
    await press('KeyI');
    expect(hints()).toContain('Tabnext field');
  });

  it('Tab leaves Conversion for the rest of the page: it doesn’t go round', async () => {
    await portra();
    await press('KeyC');
    const last = [...document.querySelectorAll<HTMLElement>('[data-component="RollConversion"] [data-ctl]')].at(-1)!;
    act(() => last.focus());
    const tab = new KeyboardEvent('keydown', { key: 'Tab', code: 'Tab', bubbles: true, cancelable: true });
    act(() => void last.dispatchEvent(tab));
    // The browser's Tab moves on from it.
    expect(tab.defaultPrevented).toBe(false);
    expect(document.activeElement).toBe(last);
  });

  it('Tab on from the film stock closes its list at once: it covers Format otherwise', async () => {
    await portra();
    const stock = document.querySelector<HTMLElement>('[role="combobox"]')!;
    act(() => stock.focus());
    expect(document.querySelector('[role="listbox"]')).not.toBeNull();
    const tab = new KeyboardEvent('keydown', { key: 'Tab', code: 'Tab', bubbles: true, cancelable: true });
    act(() => void stock.dispatchEvent(tab));
    expect(tab.defaultPrevented).toBe(false);
    // The browser's Tab: Format is the next stop.
    const format = document.querySelector<HTMLElement>('[data-ctl="rollFormat"]')!;
    act(() => format.focus());
    expect(document.querySelector('[role="listbox"]')).toBeNull();
    expect(document.activeElement).toBe(format);
    expect(d().rolls.pt.stock?.name).toBe('Kodak Portra 400');
  });

  it('Export takes the selected variant, as Open does (FR-VER-03)', async () => {
    await portra();
    await press('KeyJ'); // warm
    await press('Ctrl+KeyE');
    await settle();
    expect(s().exportPlan?.variantName).toBe('warm');
  });

  it('an offline scan’s settings stay in its folder', async () => {
    render(<App />);
    await settle();
    await press('Shift+KeyG'); // Tri-X, offline
    await press('Enter');
    const section = document.querySelector('[data-component="RollConversion"]')?.textContent;
    expect(section).toMatch(/CONVERSION · SCAN 1 · .+ · ALL 36 FRAMES/);
    expect(section).toContain('Kept in the scan’s folder — connect its drive to see and change them.');
    expect(document.querySelector('[data-component="RollConversion"] [data-ctl]')).toBeNull();
    // Its card says so too.
    expect(document.querySelector('[data-component="ScanCard"]')?.textContent).toContain('OFFLINE');
  });

  it('takes auto levels from the whole roll or each frame (FR-LVL-02)', async () => {
    await portra();
    act(() => (document.querySelector('[data-ctl="levelsFrom"]') as HTMLElement).focus());
    expect(d().rollVariant?.levels.mode).toBe('roll');
    // ↓ stops at the first choice; it never goes round.
    await press('ArrowDown');
    expect(d().rollVariant?.levels.mode).toBe('roll');
    await press('ArrowUp');
    expect(d().rollVariant?.levels.mode).toBe('frame');
    await press('ArrowDown');
    expect(d().rollVariant?.levels.mode).toBe('roll');
  });

  it('Ctrl I imports another folder as a new scan of this roll (FR-VER-01)', async () => {
    await portra();
    await press('Ctrl+KeyI');
    expect(s().screen).toBe('import');
    expect([s().imp.mode, s().imp.target]).toEqual(['existing', 'pt']);
  });

  it('N adds a variant from auto, Ctrl ⇧D duplicates, R renames in place', async () => {
    await portra();
    await press('KeyN');
    expect(variants('pt-2')).toEqual(['neutral', 'warm', 'variant 3']);
    expect(s().toastMsg).toBe('Added “variant 3” to Scan 2');
    await press('Ctrl+Shift+KeyD');
    expect(variants('pt-2')).toEqual(['neutral', 'warm', 'variant 3', 'variant 3 copy']);
    // R: the name, selected to type over; ↵ keeps it.
    await press('KeyR');
    await act(() => new Promise((r) => setTimeout(r, 0)));
    const input = document.activeElement as HTMLInputElement;
    expect(input.dataset.component).toBe('InlineRename');
    expect(input.value).toBe('variant 3 copy');
    fireEvent.change(input, { target: { value: 'night' } });
    await press('Enter');
    expect(variants('pt-2')[3]).toBe('night');
    expect(s().toastMsg).toBe('Renamed “variant 3 copy” to “night”');
    // F2, then Esc: unchanged.
    await press('F2');
    await act(() => new Promise((r) => setTimeout(r, 0)));
    fireEvent.change(document.activeElement!, { target: { value: 'day' } });
    await press('Escape');
    expect(variants('pt-2')[3]).toBe('night');
    expect(document.querySelector('[data-component="InlineRename"]')).toBeNull();
  });

  it('⇧⌫ removes a scan from the library, saying where the pick goes; a roll’s only scan removes the roll', async () => {
    await portra();
    await press('Shift+Backspace'); // Scan 2: it holds the pick
    expect(dialog()).toContain('Remove Scan 2 from the library?');
    expect(dialog()).toContain('Nothing is deleted.');
    expect(dialog()).toContain('It holds the pick — Scan 1 · default becomes the pick.');
    await press('Enter');
    expect(d().rolls.pt.scans.map((e) => e.id)).toEqual(['pt-1']);
    expect(d().rolls.pt.pick).toEqual({ scan: 'pt-1', variant: 'default' });
    expect(s().toastMsg).toBe('Removed Scan 2 from the library — its files are untouched');
    // The last one asks as the roll does, and its button says so.
    expect(document.querySelector('[data-component="ScanCard"]')?.textContent).toContain('Remove roll…');
    await press('Shift+Backspace');
    expect(s().overlay).toBe('remove');
  });
});

describe('scans and variants elsewhere', () => {
  it('switching scans keeps the frame number (FR-VER-04)', async () => {
    await portra();
    await press('Enter'); // Scan 2 · neutral, in Review
    act(() => s().go(11)); // frame 12
    await press('Escape'); // back to the roll page
    await press('KeyJ');
    await press('KeyJ'); // Scan 1 · default
    await press('Enter');
    expect(s().view).toEqual({ scan: 'pt-1', variant: 'default' });
    expect(s().active).toBe(11);
  });

  it('Ctrl ⇧D in Review duplicates the variant on show, and goes on with the copy', async () => {
    await portra();
    await press('Enter');
    act(() => s().go(4));
    await press('Ctrl+Shift+KeyD');
    expect(d().open?.variant.meta.name).toBe('neutral copy');
    expect(s().active).toBe(4);
    expect(s().toastMsg).toBe('Duplicated “neutral” as “neutral copy” — now working on the copy');
    expect(focused()).toBeNull();
  });
});
