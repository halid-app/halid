// Keys for the focused control in Edit's sidebar and the Preferences sheet
// (FR-KEY-05, -07; the handoff's v4 deck controls, v6's toggles): ↑ ↓
// adjust (⇧ coarse), ↵ or Space picks the next option and ⇧↵ the previous,
// ↵ on a slider types a value, ⌫ resets, Tab moves on, Esc goes back to the
// image. What a control is and does comes from its model (controls/).
import type { Direction, Op } from '../backend/contract.gen';
import { liveControl } from '../controls/live';
import type { ControlModel } from '../controls/model';
import { parseNumber } from '../domain/controls';
import { useApp } from '../store/app';
import { blurActive } from '../store/dom';
import { defineCommands } from './define';

const s = () => useApp.getState();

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

/** ↵ and Esc belong to an open sampler, even with a control focused. */
const free = () => !s().sampling;

const nudge = (direction: Direction, coarse = false): Op => ({ type: 'nudge', direction, coarse });

type Coarse = { coarse?: boolean } | undefined;

const css = (id: string) => (typeof CSS !== 'undefined' && CSS.escape ? CSS.escape(id) : id);

/** Focus a control of the panel on show. */
export const focusControl = (id: string) => document.querySelector<HTMLElement>(`[data-ctl="${css(id)}"]`)?.focus();

/** The value field being typed in, if any. */
const field = () => {
  const el = document.activeElement;
  return el instanceof HTMLInputElement && el.dataset.ctlInput ? el : null;
};

/** A value typed into a slider's field, set when it's a number and differs. */
export function commitField(el: HTMLInputElement) {
  const c = liveControl(el.dataset.ctlInput ?? '');
  const n = parseNumber(el.value);
  if (!c || c.kind.type !== 'range' || n === null) return;
  if (Math.abs(n - Number(c.value)) >= c.kind.step / 2) c.change({ type: 'set', value: n });
  else el.value = c.text;
}

/** A slider's value field, to type in. */
function typeValue() {
  const id = focusedId();
  const input = id ? document.querySelector<HTMLInputElement>(`[data-ctl-input="${css(id)}"]`) : null;
  input?.focus();
  input?.select();
}

/** The panel's controls in order: Tab moves round them. */
function cycle(by: 1 | -1) {
  const here = document.activeElement?.closest('[data-ctl]');
  const panel = here?.closest('[data-ctl-panel]');
  if (!here || !panel) return;
  const all = [...panel.querySelectorAll<HTMLElement>('[data-ctl]')].filter((el) => el.tabIndex >= 0);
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
  // ↵, Space and ⇧↵ never fall through to accepting the frame; on a
  // panel's button they press it.
  'control.enter': {
    title: 'Next option · type a value (sliders)',
    enabled: free,
    run: () => {
      const c = focused();
      if (!c) return 'pass';
      if (c.disabled) return;
      if (c.kind.type === 'range') return typeValue();
      c.change(nudge('increase'));
    },
  },
  'control.next': {
    title: 'Next option',
    enabled: free,
    run: () => (focused() ? void (isChoice(usable()) && usable()?.change(nudge('increase'))) : 'pass'),
  },
  'control.previous': {
    title: 'Previous option',
    enabled: free,
    run: () => (focused() ? void (isChoice(usable()) && usable()?.change(nudge('decrease'))) : 'pass'),
  },
  'control.reset': {
    title: 'Reset the control to its default',
    enabled: () => !!usable(),
    run: () => usable()?.change({ type: 'reset' }),
  },
  // In a dialog, Esc closes it instead.
  'control.leave': {
    title: 'Back to the image',
    enabled: () => free() && !s().overlay,
    run: () => blurActive(),
  },
  'control.focusNext': { title: 'Next control', run: () => cycle(1) },
  'control.focusPrevious': { title: 'Previous control', run: () => cycle(-1) },
  // While a control has focus the correction keys do nothing: Esc first.
  'control.ignore': { title: 'Correction keys are off while a control has focus', enabled: free, run: () => {} },

  'control.commit': {
    title: 'Use the typed value',
    enabled: () => !!field(),
    run: () => {
      const el = field()!;
      commitField(el);
      focusControl(el.dataset.ctlInput!);
    },
  },
  'control.revert': {
    title: 'Back to the value before typing',
    enabled: () => !!field(),
    run: () => {
      const el = field()!;
      const c = liveControl(el.dataset.ctlInput!);
      if (c) el.value = c.text;
      focusControl(el.dataset.ctlInput!);
    },
  },
});
