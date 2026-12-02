// The roll page's key-hint line: the focused element's keys while one has its own, else the page's.
import { useEffect, useState } from 'react';
import type { CommandRef } from '../../commands';
import { act, resolveHints, show, type HintSpec, type KeyHint } from '../../keys/hints';
import { activeScopes, SCREEN_SCOPES, type Scope } from '../../keys/scopes';
import { useApp } from '../../store/app';

const PAGE: HintSpec[] = [
  { keys: ['roll.down', 'roll.up'], family: 'letter', label: 'scan / variant' },
  act('roll.openVariant', 'open'),
  act('roll.setPick', 'set as pick'),
  act('roll.focusConversion', 'conversion'),
  act('roll.editFields', 'edit roll'),
  act('roll.newVariantFromAuto', 'new from auto'),
  act('roll.newVariant', 'duplicate'),
  // R; F2 too, as the shortcut sheet says.
  { keys: ['roll.rename'], family: 'letter', label: 'rename', run: 'roll.rename' },
  act('roll.changeSetup', 'change setup'),
  act('roll.removeScan', 'remove scan'),
  act('roll.deleteVariant', 'delete variant'),
  act('roll.newScan', 'new scan'),
  act('export.open', 'export'),
  act('nav.back', 'back'),
];

const dateMove = (by: { days: number } | { months: number }): CommandRef => ({ command: 'date.move', args: by });

/** By the innermost scope with keys of its own: a list open on a field, a control, a field. */
const FOCUSED: Partial<Record<Scope, HintSpec[]>> = {
  customStock: [
    show('focus.next', 'next field'),
    show('stock.addCustom', 'add stock'),
    show('stock.cancelCustom', 'back'),
  ],
  stockPicker: [
    { keys: ['stock.previous', 'stock.next'], label: 'stock list' },
    show('stock.pick', 'choose stock'),
    show('stock.close', 'close list'),
  ],
  suggestions: [
    { keys: ['suggest.previous', 'suggest.next'], label: 'suggestions' },
    show('suggest.take', 'take'),
    show('suggest.close', 'close list'),
  ],
  dateField: [
    {
      keys: [dateMove({ days: -1 }), dateMove({ days: 1 }), dateMove({ days: -7 }), dateMove({ days: 7 })],
      label: 'day',
    },
    { keys: [dateMove({ months: -1 }), dateMove({ months: 1 })], separator: '/', label: 'month' },
    show('date.pick', 'choose'),
    show('date.close', 'close'),
  ],
  rename: [show('rename.commit', 'keep the name'), show('rename.cancel', 'cancel')],
  controls: [
    show('control.focusNext', 'next'),
    { keys: ['control.increase', 'control.decrease'], label: 'change' },
    show('control.leave', 'done'),
  ],
  textInput: [show('focus.next', 'next field'), show('focus.previous', 'previous field'), show('focus.blur', 'done')],
};

/** The focused element's scopes, again whenever focus moves or a field opens or closes its list. */
function useFocusScopes(): readonly Scope[] {
  const [scopes, setScopes] = useState<readonly Scope[]>([]);
  useEffect(() => {
    const update = () => {
      const now = activeScopes(document.activeElement, useApp.getState());
      setScopes((was) => (was.join() === now.join() ? was : now));
    };
    // Focus is on the body between a focusout and the next focusin.
    const left = () => setTimeout(update, 0);
    const lists = new MutationObserver(update);
    lists.observe(document.body, { subtree: true, attributeFilter: ['data-key-scope'] });
    document.addEventListener('focusin', update);
    document.addEventListener('focusout', left);
    update();
    return () => {
      lists.disconnect();
      document.removeEventListener('focusin', update);
      document.removeEventListener('focusout', left);
    };
  }, []);
  return scopes;
}

export function useRollHints(): { hints: KeyHint[]; editing: boolean } {
  const scopes = useFocusScopes();
  const own = scopes.find((s) => FOCUSED[s]);
  const specs = own && FOCUSED[own];
  return specs
    ? // A text field's chain stops at it, but Tab and Shift Tab are still the page's, natively.
      { hints: resolveHints(specs, [...scopes, ...SCREEN_SCOPES.roll]), editing: true }
    : { hints: resolveHints(PAGE, SCREEN_SCOPES.roll), editing: false };
}
