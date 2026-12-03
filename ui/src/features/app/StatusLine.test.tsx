// The status line (SPEC §10): the last message stays on the page it was said on, until the next.
import { act, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { App } from '../../App';
import { useTip } from '../../store/tip';
import { s, settle } from '../../test/edit';
import { labelTipOnFocus } from './LabelTip';
import { StatusLine } from './StatusLine';

const lines = () => [...document.querySelectorAll('[data-component="KeyHintLine"] [data-component="StatusLine"]')];
const said = () => lines().map((l) => l.textContent);

afterEach(() => vi.useRealTimers());

describe('the status line', () => {
  it('keeps the last message until the next, and forgets it on another page', async () => {
    vi.useFakeTimers();
    render(<App />);
    await settle();
    expect(said()).toEqual(['']);
    act(() => s().toast('Removed from library — files untouched'));
    act(() => vi.advanceTimersByTime(60_000));
    expect(said()).toEqual(['Removed from library — files untouched']);
    act(() => s().toast('Nothing to export'));
    expect(said()).toEqual(['Nothing to export']);
    // The import has the line too, empty: the message was the library's.
    act(() => s().goImport());
    expect(said()).toEqual(['']);
    // Said on arriving, it's this page's.
    act(() => {
      s().goLibrary();
      s().toast('Welcome back');
    });
    expect(said()).toEqual(['Welcome back']);
  });

  it('can be reached with Tab, and shows a message cut off whole as a tip', async () => {
    render(<App />);
    await settle();
    act(() => s().toast('A message too long for its place'));
    const text = lines()[0].querySelector('button')!;
    expect(text.tabIndex).toBe(0);
    // jsdom lays nothing out: a message wider than its box, as a narrow window cuts it.
    Object.defineProperty(text, 'scrollWidth', { value: 400 });
    Object.defineProperty(text, 'clientWidth', { value: 120 });
    act(() => text.focus());
    expect(document.querySelector('[data-component="InfoTipPopover"]')?.textContent).toBe(
      'A message too long for its place',
    );
    act(() => text.blur());
    expect(document.querySelector('[data-component="InfoTipPopover"]')).toBeNull();
  });

  it('says the tip of the control keyboard focus is on, until focus leaves its row', async () => {
    const { rerender } = render(
      <>
        <div {...labelTipOnFocus('Sets how dense the shadows print')}>
          <button type="button">Shadows</button>
        </div>
        <div {...labelTipOnFocus('Sets how bright the highlights print')}>
          <button type="button">Highlights</button>
        </div>
        <button type="button">Next</button>
        <StatusLine />
      </>,
    );
    act(() => screen.getByRole('button', { name: 'Shadows' }).focus());
    expect(document.querySelector('[data-component="FocusTip"]')?.textContent).toBe('Sets how dense the shadows print');
    expect(document.querySelector('[data-component="InfoTipPopover"]')).toBeNull();
    // Straight on to the next control's tip.
    act(() => screen.getByRole('button', { name: 'Highlights' }).focus());
    expect(document.querySelector('[data-component="FocusTip"]')?.textContent).toBe(
      'Sets how bright the highlights print',
    );
    act(() => screen.getByRole('button', { name: 'Next' }).focus());
    expect(document.querySelector('[data-component="FocusTip"]')).toBeNull();
    // A message said meanwhile takes the line.
    act(() => screen.getByRole('button', { name: 'Shadows' }).focus());
    act(() => s().toast('Nothing to export'));
    expect(document.querySelector('[data-component="FocusTip"]')).toBeNull();
    expect(document.querySelector('[data-component="StatusLine"]')?.textContent).toBe('Nothing to export');
    // Its row taken away with focus still in it, as when the page changes: no blur comes.
    act(() => screen.getByRole('button', { name: 'Next' }).focus());
    act(() => screen.getByRole('button', { name: 'Shadows' }).focus());
    expect(document.querySelector('[data-component="FocusTip"]')).not.toBeNull();
    await act(async () => rerender(<StatusLine />));
    expect(document.querySelector('[data-component="FocusTip"]')).toBeNull();
    expect(useTip.getState().focusTip).toBeNull();
  });
});
