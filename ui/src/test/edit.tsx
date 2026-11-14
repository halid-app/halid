// Driving the real app by keyboard in tests (NFR-KEY-01): rendered on the
// mock backend (the real core, as WebAssembly), keys pressed on whatever
// has focus, as a browser sends them, and the state read once the backend
// is idle.
import { act, render } from '@testing-library/react';
import { expect, onTestFinished, vi } from 'vitest';
import { App } from '../App';
import { backend } from '../backend';
import { RUN_MS } from '../domain/runs';
import { useApp } from '../store/app';
import { useData } from '../store/data';

export const s = () => useApp.getState();
export const d = () => useData.getState();
/** The open scan's active frame. */
export const frame = () => d().frames[d().open!.frameIds[s().active]];
export const variant = () => d().open!.variant;
/** The focused control's ID. */
export const focused = () => document.activeElement?.closest('[data-ctl]')?.getAttribute('data-ctl') ?? null;

const KEYS: Record<string, string> = {
  Enter: 'Enter',
  Space: ' ',
  Escape: 'Escape',
  Backspace: 'Backspace',
  Tab: 'Tab',
  ArrowUp: 'ArrowUp',
  ArrowDown: 'ArrowDown',
  ArrowLeft: 'ArrowLeft',
  ArrowRight: 'ArrowRight',
  Equal: '=',
  Comma: ',',
  Period: '.',
  BracketRight: ']',
};

/** Until the backend is idle and the UI has applied what came back. */
export const settle = () =>
  act(async () => {
    await backend().idle();
    // A macrotask: every chained continuation of the actions has run by then.
    if (vi.isFakeTimers()) await vi.advanceTimersByTimeAsync(0);
    else await new Promise((r) => setTimeout(r, 0));
  });

/** Press "KeyW", "Shift+ArrowUp", "Ctrl+Comma" … on the focused element. */
export async function press(combo: string) {
  const parts = combo.split('+');
  const code = parts.pop()!;
  const letter = /^Key([A-Z])$/.exec(code)?.[1];
  const digit = /^Digit(\d)$/.exec(code)?.[1];
  const shift = parts.includes('Shift');
  const key = letter ? (shift ? letter : letter.toLowerCase()) : (digit ?? KEYS[code] ?? code);
  const init = {
    key,
    code,
    shiftKey: shift,
    ctrlKey: parts.includes('Ctrl'),
    altKey: parts.includes('Alt'),
    bubbles: true,
    cancelable: true,
  };
  const target = document.activeElement ?? document.body;
  // A browser activates a focused button with Enter (and Space, on its way
  // up) when no key binding took the key; jsdom doesn't.
  const button = target instanceof HTMLButtonElement && !init.ctrlKey && !init.altKey ? target : null;
  await act(async () => {
    const down = new KeyboardEvent('keydown', init);
    target.dispatchEvent(down);
    if (button && key === 'Enter' && !down.defaultPrevented) button.click();
    target.dispatchEvent(new KeyboardEvent('keyup', init));
    if (button && key === ' ' && !down.defaultPrevented) button.click();
  });
  await settle();
}

/** A CineStill frame in Edit (16, CORRECTED D+2 M−1, by default), on a tab. */
export async function openEdit(tab?: string, index = 15) {
  await s().openScan('cs', index);
  useApp.setState({ screen: 'detail' });
  render(<App />);
  await settle();
  if (tab) await press(`Digit${['Lab', 'Base', 'Levels', 'Frame', 'Export'].indexOf(tab) + 1}`);
}

/** Tab from the image to a control of the tab on show. */
export async function focusControl(id: string) {
  await press('Tab');
  for (let i = 0; i < 30 && focused() !== id; i++) await press('Tab');
  expect(focused()).toBe(id);
}

/**
 * The clock held still for the rest of the test, so keys pressed one after
 * another are one run however slowly a busy machine presses them; `later`
 * moves it on past a run (domain/runs.ts).
 */
export function holdClock() {
  let now = Date.now();
  vi.spyOn(Date, 'now').mockImplementation(() => now);
  onTestFinished(() => vi.mocked(Date.now).mockRestore());
  return { later: () => void (now += RUN_MS) };
}
