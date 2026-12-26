// Keys for the focused control (FR-KEY-05, -07); what a control is and does comes from its model (controls/).
import type { Direction, Op } from '../backend/contract.gen';
import { liveControl } from '../controls/live';
import type { ControlModel } from '../controls/model';
import { parseNumber } from '../domain/controls';
import { blurActive, cssEscape, focusControl } from '../store/dom';
import { defineCommands } from './define';

/** The focused element's control, by its `data-ctl`. */
const focusedId = () => {
  const el = document.activeElement;
  return el instanceof Element ? (el.closest('[data-ctl]')?.getAttribute('data-ctl') ?? null) : null;
};

const focused = (): ControlModel | undefined => {
  const id = focusedId();
  return id ? liveControl(id) : undefined;
};

const usable = () => {
  const c = focused();
  return c && !c.disabled ? c : undefined;
};

const isChoice = (c: ControlModel | undefined) => c?.kind.type === 'choice' || c?.kind.type === 'toggle';

const nudge = (direction: Direction, coarse = false): Op => ({ type: 'nudge', direction, coarse });

/** Enter, Space and Shift+Enter go round a choice; ↑ ↓ stop at its ends. */
const round = (direction: Direction): Op => ({ type: 'cycle', direction });

type Coarse = { coarse?: boolean } | undefined;

const field = () => {
  const el = document.activeElement;
  return el instanceof HTMLInputElement && el.dataset.ctlInput ? el : null;
};

/** Set when it's a number and differs. */
export function commitField(el: HTMLInputElement) {
  const c = liveControl(el.dataset.ctlInput ?? '');
  const n = parseNumber(el.value);
  if (!c || c.kind.type !== 'range' || n === null) return;
  if (Math.abs(n - Number(c.value)) >= c.kind.step / 2) c.change({ type: 'set', value: n });
  else el.value = c.text;
}

// A key typed on the control begins the value; without one, the value is selected to type over.
function typeValue(text?: string) {
  const id = focusedId();
  const input = id ? document.querySelector<HTMLInputElement>(`[data-ctl-input="${cssEscape(id)}"]`) : null;
  if (!input) return;
  input.focus();
  if (text === undefined) return input.select();
  input.value = text;
  input.setSelectionRange(text.length, text.length);
}

/** The controls in `root` that take focus now. */
export const controlStops = (root: ParentNode) =>
  [...root.querySelectorAll<HTMLElement>('[data-ctl]')].filter((el) => el.tabIndex >= 0 && !el.matches(':disabled'));

/** Edit's sidebar goes round (`data-ctl-panel`); elsewhere a control is one Tab stop among the page's or the dialog's. */
function cycle(by: 1 | -1) {
  const here = document.activeElement?.closest('[data-ctl]');
  const panel = here?.closest('[data-ctl-panel]');
  if (!here || !panel) return 'pass';
  const all = controlStops(panel);
  const at = all.indexOf(here as HTMLElement);
  all[(at + by + all.length) % all.length]?.focus();
}

export const controlCommands = defineCommands({
  'control.increase': {
    title: 'Adjust the control up',
    enabled: () => !!usable(),
    run: (a: Coarse) => usable()?.change(nudge('increase', !!a?.coarse)),
  },
  'control.decrease': {
    title: 'Adjust the control down',
    enabled: () => !!usable(),
    run: (a: Coarse) => usable()?.change(nudge('decrease', !!a?.coarse)),
  },
  // Never accepting the frame: on a panel's button they press it; an open mode takes them (keys/scopes.ts).
  'control.enter': {
    title: 'Next option · type a value (sliders)',
    run: () => {
      const c = focused();
      if (!c) return 'pass';
      if (c.disabled) return;
      if (c.kind.type === 'range') return typeValue();
      c.change(round('increase'));
    },
  },
  'control.type': {
    title: 'Type a value',
    run: (a: { text: string }) => {
      const c = focused();
      if (c?.kind.type !== 'range') return 'pass';
      if (!c.disabled) typeValue(a.text);
    },
  },
  'control.next': {
    title: 'Next option',
    run: () => (focused() ? void (isChoice(usable()) && usable()?.change(round('increase'))) : 'pass'),
  },
  'control.previous': {
    title: 'Previous option',
    run: () => (focused() ? void (isChoice(usable()) && usable()?.change(round('decrease'))) : 'pass'),
  },
  'control.reset': {
    title: 'Reset the control to its default',
    enabled: () => !!usable(),
    run: () => usable()?.change({ type: 'reset' }),
  },
  // In a dialog or a mode, Esc closes or cancels it instead (keys/scopes.ts).
  'control.leave': { title: 'Back to the image', run: () => blurActive() },
  'control.focusNext': { title: 'Next control', run: () => cycle(1) },
  'control.focusPrevious': { title: 'Previous control', run: () => cycle(-1) },
  // While a control has focus the correction keys do nothing: Esc first.
  'control.ignore': { title: 'Correction keys are off while a control has focus', run: () => {} },

  'control.commit': {
    title: 'Use the typed value',
    run: () => {
      const el = field();
      if (!el) return;
      commitField(el);
      focusControl(el.dataset.ctlInput!);
    },
  },
  'control.revert': {
    title: 'Back to the value before typing',
    run: () => {
      const el = field();
      if (!el) return;
      const c = liveControl(el.dataset.ctlInput!);
      if (c) el.value = c.text;
      focusControl(el.dataset.ctlInput!);
    },
  },
});
