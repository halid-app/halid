// Driving the real app by keyboard in tests (NFR-KEY-01), on the mock backend: the real core, as WebAssembly.
import { act, render } from '@testing-library/react';
import { expect, onTestFinished, vi } from 'vitest';
import { App } from '../App';
import { backend } from '../backend';
import { RUN_MS } from '../domain/runs';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { step, stopIfLate } from './late';

export const s = () => useApp.getState();
export const d = () => useData.getState();
export const frame = () => d().frames[d().open!.frameIds[s().active]];
export const variant = () => d().open!.variant;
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
  step(async () => {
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
  // A browser clicks a focused button on Enter (and Space, on keyup) when no binding took the key; jsdom doesn't.
  const button = target instanceof HTMLButtonElement && !init.ctrlKey && !init.altKey ? target : null;
  await step(async () => {
    const down = new KeyboardEvent('keydown', init);
    target.dispatchEvent(down);
    if (button && key === 'Enter' && !down.defaultPrevented) button.click();
    target.dispatchEvent(new KeyboardEvent('keyup', init));
    if (button && key === ' ' && !down.defaultPrevented) button.click();
  });
  await settle();
}

/** A CineStill frame in Edit (16, CORRECTED D+2 M−1, by default), on a tab; or another roll's (`hp`: HP5, 6×6). */
export async function openEdit(tab?: string, index = 15, roll = 'cs') {
  stopIfLate();
  await s().openScan(roll, index);
  stopIfLate();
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

/** Focus a control where Tab is the browser's, which jsdom doesn't move: a dialog's, a page's. */
export const focusOn = (id: string) => {
  stopIfLate();
  return act(() => document.querySelector<HTMLElement>(`[data-ctl="${id}"]`)!.focus());
};

/** The clock held still, so keys pressed one after another are one run however slow the machine; `later` ends a run. */
export function holdClock() {
  let now = Date.now();
  vi.spyOn(Date, 'now').mockImplementation(() => now);
  onTestFinished(() => vi.mocked(Date.now).mockRestore());
  return { later: () => void (now += RUN_MS) };
}
