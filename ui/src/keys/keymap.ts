// The key maps (SPEC §7.2–§7.4): every key binding in the app, as data, in the
// two presets, Letters and Numpad (FR-KEY-02).
// A binding maps keys, within a scope, to a command. Hints, the shortcut
// sheet, key caps and button labels are all derived from this table, so
// changing a key here changes it everywhere. Order matters only for
// display: the first binding of a command is its primary key. Letters match
// either case and print as written: vi-style motions in lower case (`j k`).
import type { KeyOverride, KeyPreset, LabControl } from '../backend/contract.gen';
import { PASTE_GROUPS } from '../domain/paste';
import { ARROWS } from '../domain/region';
import { correctionCommand, type CorrectionId } from '../domain/steps';
import { DETAIL_TABS } from '../domain/types';
import type { ArgsTuple, CommandId } from '../commands';
import { preferences, useData } from '../store/data';
import { parseKeys, sameChord, withModifier, type KeySequence, type Modifier } from './chord';
import type { Scope } from './scopes';

/** An action: a command, its arguments, and the scope its keys work in. */
export interface Action {
  scope: Scope;
  command: CommandId;
  args?: unknown;
}

export interface Binding extends Action {
  keys: KeySequence;
  /** Shown in hints and the shortcut sheet. Alternates and modifier variants are not. */
  hint: boolean;
}

export const actionOf = (b: Binding): Action => ({ scope: b.scope, command: b.command, args: b.args });

/** An action's identity, a binding's or an override's: the same for the same scope, command and arguments. */
export const actionKey = (a: { scope: string; command: string; args?: unknown }) =>
  `${a.scope} ${a.command} ${JSON.stringify(a.args ?? null)}`;

/** A binding of `keys`, in the notation or parsed. */
const bind = <C extends CommandId>(
  scope: Scope,
  keys: string | KeySequence,
  command: C,
  ...args: ArgsTuple<C>
): Binding => ({
  scope,
  keys: typeof keys === 'string' ? parseKeys(keys) : keys,
  command,
  args: args[0],
  hint: true,
});

/** Held with a correction key: ×4 steps (SPEC §5.2). */
export const COARSE: Modifier = 'Shift';

/** A working alternate that isn't advertised (PageUp for ↑, Shift+W for ×4 …). */
const quiet = (b: Binding): Binding => ({ ...b, hint: false });

/** Keys with COARSE held: a correction's coarse step, a move's or a pan's further one. */
const coarse = (keys: KeySequence): KeySequence => [withModifier(keys[0], COARSE), ...keys.slice(1)];

/** A binding, then its quiet twin with COARSE held, which tells its command so (`coarse`). */
const withCoarse = (b: Binding): Binding[] => [
  b,
  quiet({ ...b, keys: coarse(b.keys), args: { ...(b.args as object | undefined), coarse: true } }),
];

/** A step and its + and − keys. */
type CorrectionRows = readonly (readonly [LabControl, string, string])[];

/**
 * Letters' correction block: + on the top row, − on the home row, TONE under
 * the left hand and COLOUR under the right, as Edit's Lab tab lays them out
 * (SPEC §7.2).
 */
const LETTER_ROWS: CorrectionRows = [
  ['d', 'W', 'S'],
  ['k', 'E', 'D'],
  ['s', 'R', 'F'],
  ['c', 'U', 'J'],
  ['m', 'I', 'K'],
  ['y', 'O', 'L'],
];

/** Numpad's: one hand on the keypad, + above − (SPEC §7.3). */
const NUMPAD_ROWS: CorrectionRows = [
  ['d', 'Num7', 'Num4'],
  ['k', 'NumMultiply', 'NumDivide'],
  ['s', 'NumDecimal', 'Num0'],
  ['c', 'Num8', 'Num5'],
  ['m', 'Num9', 'Num6'],
  ['y', 'NumAdd', 'NumSubtract'],
];

/** A correction row's keys and its commands: + then −. */
const correctionKeys = (rows: CorrectionRows): (readonly [KeySequence, CorrectionId])[] =>
  rows.flatMap(([k, up, down]) => [
    [parseKeys(up), correctionCommand(k, 1)] as const,
    [parseKeys(down), correctionCommand(k, -1)] as const,
  ]);

const corrections = (rows: CorrectionRows): Binding[] =>
  correctionKeys(rows).flatMap(([keys, command]) => withCoarse(bind('edit', keys, command)));

/** Every key the correction block takes in Edit: each, and with COARSE held. */
const blockKeys = (rows: CorrectionRows): KeySequence[] =>
  correctionKeys(rows).flatMap(([keys]) => [keys, coarse(keys)]);

/** While a control has focus, the correction keys do nothing (Esc goes back to the image). */
const correctionsOnControls = (rows: CorrectionRows): Binding[] =>
  blockKeys(rows).map((k) => quiet(bind('controls', k, 'control.ignore')));

/**
 * In Review the keys that change a frame don't: they say where changes are
 * made (FR-LAB-20). Keys Review already uses to move (`j`, `k`, `l`) keep
 * moving.
 */
const pointingToEdit = (keys: readonly KeySequence[], review: readonly Binding[]): Binding[] =>
  keys
    .map((k) => quiet(bind('review', k, 'review.pointToEdit')))
    .filter((b) => !review.some((r) => r.keys.length === 1 && sameChord(r.keys[0], b.keys[0])));

/**
 * The frame's changes besides the correction block, Edit's alone: Review
 * changes no frame (FR-LAB-20), so in Review their keys point to Edit too.
 */
const FRAME_EDITS: readonly Binding[] = [
  bind('edit', 'Ctrl+Shift+Enter', 'frame.applyToRemaining'),
  bind('edit', '=', 'frame.copyPrevious'),
  bind('edit', 'Backspace', 'frame.reset'),
  bind('edit', 'Ctrl+Backspace', 'frame.resetCorrections'),
  bind('edit', 'Ctrl+Shift+V', 'frame.pasteChoose'),
  // The frame's own history (FR-LAB-11). The library and the roll page undo theirs.
  bind('edit', 'Ctrl+Z', 'frame.undo'),
  bind('edit', 'Ctrl+Shift+Z', 'frame.redo'),
];

/** Review's own keys: moving by frame and strip, accepting a strip, its layouts. */
const REVIEW: readonly Binding[] = [
  bind('review', 'h', 'frame.previous'),
  bind('review', 'l', 'frame.next'),
  bind('review', 'Up', 'strip.previous'),
  bind('review', 'Down', 'strip.next'),
  bind('review', 'j', 'strip.next'),
  bind('review', 'k', 'strip.previous'),
  quiet(bind('review', 'PageUp', 'strip.previous')),
  quiet(bind('review', 'PageDown', 'strip.next')),
  bind('review', 'Shift+Enter', 'strip.accept'),
  // Several frames (FR-ROLL-03).
  bind('review', 'Shift+Left', 'select.previous'),
  bind('review', 'Shift+Right', 'select.next'),
  bind('review', 'Shift+Up', 'select.previousStrip'),
  bind('review', 'Shift+Down', 'select.nextStrip'),
  bind('review', 'Shift+Home', 'select.first'),
  bind('review', 'Shift+End', 'select.last'),
  bind('selection', 'Esc', 'select.clear'),
  bind('review', 'V', 'review.cycleLayout'),
];

/**
 * A preset's own bindings, but for Review's and what the correction block
 * makes: its keys for the frame first (so hints show them). Every other key
 * is the same in both.
 */
const source = (frameKeys: Binding[]): readonly Binding[] => [
  // ---- focused controls ------------------------------------------------------
  // A slider's value field: ↵ uses what was typed, Esc goes back to the value.
  bind('controlField', 'Enter', 'control.commit'),
  bind('controlField', 'Esc', 'control.revert'),
  bind('textInput', 'Esc', 'focus.blur'),
  bind('button', 'Enter', 'native.activate'),
  bind('button', 'Space', 'native.activate'),

  // Edit's sidebar and the Preferences sheet (FR-KEY-05, -07).
  ...withCoarse(bind('controls', 'Up', 'control.increase')),
  ...withCoarse(bind('controls', 'Down', 'control.decrease')),
  bind('controlOptions', 'Enter', 'control.enter'),
  bind('controlOptions', 'Space', 'control.next'),
  bind('controlOptions', 'Shift+Enter', 'control.previous'),
  bind('controls', 'Backspace', 'control.reset'),
  quiet(bind('controls', 'Delete', 'control.reset')),
  bind('controls', 'Tab', 'control.focusNext'),
  bind('controls', 'Shift+Tab', 'control.focusPrevious'),
  bind('controlLeave', 'Esc', 'control.leave'),

  // Esc is the text field's own; ↵ and ↓ also leave the search for the results.
  bind('librarySearch', 'Enter', 'focus.blur'),
  bind('librarySearch', 'Down', 'focus.blur'),

  bind('stockPicker', 'Up', 'stock.previous'),
  bind('stockPicker', 'Down', 'stock.next'),
  bind('stockPicker', 'Enter', 'stock.pick'),
  bind('stockPicker', 'Esc', 'stock.close'),
  bind('tokenList', 'Up', 'template.previousToken'),
  bind('tokenList', 'Down', 'template.nextToken'),
  bind('tokenList', 'Enter', 'template.insertToken'),
  bind('tokenList', 'Tab', 'template.insertToken'),
  bind('tokenList', 'Esc', 'template.closeTokens'),
  bind('suggestions', 'Up', 'suggest.previous'),
  bind('suggestions', 'Down', 'suggest.next'),
  bind('suggestions', 'Enter', 'suggest.take'),
  bind('suggestions', 'Esc', 'suggest.close'),
  // "+ Add custom stock": its form, inside the picker.
  bind('customStock', 'Enter', 'stock.addCustom'),
  bind('customStock', 'Esc', 'stock.cancelCustom'),

  bind('dateField', 'Left', 'date.move', { days: -1 }),
  bind('dateField', 'Right', 'date.move', { days: 1 }),
  bind('dateField', 'Up', 'date.move', { days: -7 }),
  bind('dateField', 'Down', 'date.move', { days: 7 }),
  bind('dateField', 'PageUp', 'date.move', { months: -1 }),
  bind('dateField', 'PageDown', 'date.move', { months: 1 }),
  bind('dateField', 'Enter', 'date.pick'),
  bind('dateField', 'Esc', 'date.close'),
  bind('dateField', 'Tab', 'date.leave'),

  bind('palette', 'Ctrl+J', 'palette.next'),
  bind('palette', 'Ctrl+N', 'palette.next'),
  bind('palette', 'Down', 'palette.next'),
  bind('palette', 'Ctrl+K', 'palette.previous'),
  bind('palette', 'Ctrl+P', 'palette.previous'),
  bind('palette', 'Up', 'palette.previous'),
  bind('palette', 'Enter', 'palette.run'),
  bind('palette', 'Esc', 'palette.close'),

  // ---- dialogs and the sleeve page ---------------------------------------------
  bind('dialog', 'Esc', 'dialog.close'),
  bind('dialog.keys', '/', 'shortcuts.search'),
  quiet(bind('dialog.keys', 'Ctrl+F', 'shortcuts.search')),
  // Keys: j k and ↑ ↓ move, as in the queue; ↵ waits for the new key.
  bind('dialog.keymap', 'Up', 'keymap.previous'),
  bind('dialog.keymap', 'Down', 'keymap.next'),
  bind('dialog.keymap', 'j', 'keymap.next'),
  bind('dialog.keymap', 'k', 'keymap.previous'),
  bind('dialog.keymap', 'Enter', 'keymap.change'),
  bind('dialog.keymap', 'Backspace', 'keymap.reset'),
  bind('dialog.keymap', '/', 'keymap.search'),
  quiet(bind('dialog.keymap', 'Ctrl+F', 'keymap.search')),
  // Help: j k and ↑ ↓ choose, ↵ opens.
  bind('dialog.help', 'Up', 'help.previous'),
  bind('dialog.help', 'Down', 'help.next'),
  bind('dialog.help', 'j', 'help.next'),
  bind('dialog.help', 'k', 'help.previous'),
  bind('dialog.help', 'Enter', 'help.run'),
  // Its search field: ↑ ↓ move the list under the typing, ↵ waits for the key.
  bind('keymapSearch', 'Up', 'keymap.previous'),
  bind('keymapSearch', 'Down', 'keymap.next'),
  bind('keymapSearch', 'Enter', 'keymap.change'),
  bind('dialog.export', 'Enter', 'export.accepted'),
  bind('dialog.export', 'A', 'export.all'),
  bind('dialog.export', 'S', 'export.toggleSettings'),
  bind('dialog.export', 'F', 'export.switchScope'),
  // j k, and ↑ ↓: the sheet's order.
  bind('dialog.queue', 'j', 'queue.next'),
  bind('dialog.queue', 'k', 'queue.previous'),
  bind('dialog.queue', 'Up', 'queue.previous'),
  bind('dialog.queue', 'Down', 'queue.next'),
  bind('dialog.queue', 'Backspace', 'queue.cancel'),
  bind('dialog.queue', 'Enter', 'queue.reveal'),
  bind('dialog.queue', 'C', 'queue.clear'),
  bind('dialog.quit', 'Enter', 'quit.confirm'),
  bind('dialog.update', 'Enter', 'update.install'),
  bind('dialog.remove', 'Enter', 'remove.confirm'),
  bind('dialog.delVar', 'Enter', 'variant.deleteConfirm'),
  bind('dialog.removeScan', 'Enter', 'removeScan.confirm'),
  bind('dialog.startOver', 'Enter', 'startOver.confirm'),
  bind('dialog.bringBack', 'Enter', 'bringBack.confirm'),
  bind('dialog.setups', 'Up', 'setups.up'),
  bind('dialog.setups', 'Down', 'setups.down'),
  bind('dialog.setups', 'k', 'setups.up'),
  bind('dialog.setups', 'j', 'setups.down'),
  bind('dialog.setups', 'Enter', 'setups.enter'),
  bind('dialog.setups', 'N', 'setups.new'),
  bind('dialog.confirmSetup', 'Enter', 'setup.apply'),
  bind('dialog.importSettings', 'Enter', 'importSettings.main'),
  bind('dialog.importSettings', 'S', 'importSettings.startOver'),
  bind('dialog.importSettings', 'N', 'importSettings.newVariant'),
  bind('dialog.newerSetup', 'Enter', 'setup.takeNewer'),
  bind('dialog.newerSetup', 'K', 'setup.keepOwn'),
  // The named libraries: j k and ↑ ↓ choose, as in the setup library.
  ...(['dialog.recipes', 'dialog.presets'] as const).flatMap((scope) => [
    bind(scope, 'Up', 'named.up'),
    bind(scope, 'Down', 'named.down'),
    bind(scope, 'k', 'named.up'),
    bind(scope, 'j', 'named.down'),
    bind(scope, 'Enter', 'named.enter'),
    bind(scope, 'Backspace', 'named.delete'),
  ]),
  bind('dialog.recipes', 'N', 'recipes.new'),
  bind('dialog.recipes', 'T', 'recipes.take'),
  bind('dialog.presets', 'N', 'presets.saveAs'),
  bind('nameField', 'Enter', 'nameField.keep'),
  bind('nameField', 'Esc', 'nameField.revert'),
  bind('dialog.relinkNotice', 'Enter', 'relink.ok'),
  bind('dialog.relinkError', 'Enter', 'relink.another'),
  ...PASTE_GROUPS.map(({ group }, i) => bind('dialog.paste', String(i + 1), 'paste.toggle', { group })),
  bind('dialog.paste', 'Enter', 'paste.confirm'),

  bind('sleeve', 'Enter', 'sleeve.openRoll'),
  bind('sleeve', 'o', 'sleeve.openScan'),
  bind('sleeve', 'Left', 'sleeve.previous'),
  bind('sleeve', 'Right', 'sleeve.next'),
  bind('sleeve', 'h', 'sleeve.previous'),
  bind('sleeve', 'l', 'sleeve.next'),
  quiet(bind('sleeve', 'k', 'sleeve.previous')),
  quiet(bind('sleeve', 'j', 'sleeve.next')),
  bind('sleeve', 'Esc', 'sleeve.close'),

  // ---- library -----------------------------------------------------------------
  bind('library', '/', 'library.search'),
  bind('library', 'Ctrl+F', 'library.search'),
  bind('library', 'j', 'library.down'),
  bind('library', 'k', 'library.up'),
  bind('library', 'Down', 'library.down'),
  bind('library', 'Up', 'library.up'),
  bind('library', 'h', 'library.left'),
  bind('library', 'l', 'library.right'),
  bind('library', 'Left', 'library.left'),
  bind('library', 'Right', 'library.right'),
  bind('library', 'g g', 'library.first'),
  bind('library', 'Shift+g', 'library.last'),
  bind('library', '[', 'library.previousMonth'),
  bind('library', ']', 'library.nextMonth'),
  bind('library', 'Enter', 'library.openRoll'),
  bind('library', 'o', 'library.openScan'),
  bind('library', 'Space', 'library.openSleeve'),
  bind('library', 'V', 'library.toggleView'),
  bind('library', 'f', 'library.toggleFilters'),
  // The library's history: a deleted variant comes back (§7.4).
  bind('libraryPages', 'Ctrl+Z', 'library.undo'),
  bind('libraryPages', 'Ctrl+Shift+Z', 'library.redo'),

  // ---- roll page -----------------------------------------------------------------
  bind('roll', 'Up', 'roll.up'),
  bind('roll', 'Down', 'roll.down'),
  bind('roll', 'j', 'roll.down'),
  bind('roll', 'k', 'roll.up'),
  bind('roll', 'Enter', 'roll.openVariant'),
  quiet(bind('roll', 'o', 'roll.openVariant')),
  bind('roll', 'P', 'roll.setPick'),
  bind('roll', 'i', 'roll.editFields'),
  bind('roll', 'U', 'roll.changeSetup'),
  quiet(bind('roll', 'E', 'roll.editFields')),
  bind('roll', 'N', 'roll.newVariantFromAuto'),
  bind('roll', 'Ctrl+Shift+D', 'roll.newVariant'),
  bind('roll', 'R', 'roll.rename'),
  bind('roll', 'F2', 'roll.rename'),
  bind('roll', 'Shift+Backspace', 'roll.removeScan'),
  quiet(bind('roll', 'Shift+Delete', 'roll.removeScan')),
  bind('roll', 'Backspace', 'roll.deleteVariant'),
  quiet(bind('roll', 'Delete', 'roll.deleteVariant')),
  bind('rename', 'Enter', 'rename.commit'),
  bind('rename', 'Esc', 'rename.cancel'),
  bind('roll', 'Ctrl+I', 'roll.newScan'),

  // ---- import ----------------------------------------------------------------------
  bind('import', 'Enter', 'import.next'),
  bind('import', 'Backspace', 'import.back'),
  bind('import', 'F', 'import.chooseFolder'),
  bind('import', 'Left', 'import.previousFolder'),
  bind('import', 'Right', 'import.nextFolder'),
  bind('import', 'h', 'import.previousFolder'),
  bind('import', 'l', 'import.nextFolder'),
  bind('import', 'S', 'import.flipSide'),
  bind('import', 'Up', 'import.choosePrevious'),
  bind('import', 'Down', 'import.chooseNext'),
  bind('import', 'j', 'import.chooseNext'),
  bind('import', 'k', 'import.choosePrevious'),

  // ---- Review and Edit ---------------------------------------------------------------
  ...frameKeys,
  bind('scan', 'Left', 'frame.previous'),
  bind('scan', 'Right', 'frame.next'),
  bind('scan', 'Home', 'frame.first'),
  bind('scan', 'End', 'frame.last'),
  bind('scan', 'Enter', 'frame.accept'),
  bind('scan', 'Space', 'frame.toggleAccept'),
  bind('scan', 'Ctrl+Shift+D', 'variant.duplicateOpen'),
  bind('scan', 'X', 'frame.skip'),
  bind('scan', 'Z', 'view.toggleEdit'),
  bind('scan', 'B', 'view.cycleSurround'),
  bind('scan', '\\', 'view.before'),

  ...FRAME_EDITS,
  quiet(bind('edit', 'Shift+Enter', 'frame.accept')),
  ...DETAIL_TABS.map((tab, i) => bind('edit', String(i + 1), 'edit.tab', { tab })),
  bind('edit', 'Tab', 'edit.focusControls'),
  quiet(bind('edit', 'Shift+Tab', 'edit.focusControlsLast')),
  bind('edit', 'C', 'edit.crop'),
  bind('edit', 'Shift+C', 'edit.corners'),
  bind('edit', 'P', 'edit.toggleClipping'),
  bind('edit', 'Ctrl+=', 'view.zoomIn'),
  bind('edit', 'Ctrl+-', 'view.zoomOut'),
  quiet(bind('edit', 'Ctrl+NumAdd', 'view.zoomIn')),
  quiet(bind('edit', 'Ctrl+NumSubtract', 'view.zoomOut')),
  bind('edit', 'Ctrl+0', 'view.zoomFit'),
  bind('edit', 'Ctrl+1', 'view.zoom100'),
  ...ARROWS.flatMap(({ key, dx, dy }) => withCoarse(bind('edit', `Alt+${key}`, 'view.pan', { dx, dy }))),
  bind('edit', '[', 'edit.rotateLeft'),
  bind('edit', ']', 'edit.rotateRight'),
  bind('edit', 'H', 'edit.flip'),
  bind('edit', 'Shift+H', 'edit.flipScan'),
  bind('edit', 'Ctrl+B', 'edit.toggleSidebar'),

  // ---- a mode open in Edit: a sampler, crop mode, the frame's corners -------------------
  bind('mode', 'Enter', 'mode.apply'),
  quiet(bind('mode', 'NumEnter', 'mode.apply')),
  bind('mode', 'Esc', 'mode.cancel'),
  ...ARROWS.flatMap(({ key, edge, dx, dy }) => [
    ...withCoarse(bind('mode', key, 'mode.move', { dx, dy })),
    bind('mode', `Alt+${key}`, 'mode.resize', { edge, out: true }),
    bind('mode', `Alt+Shift+${key}`, 'mode.resize', { edge, out: false }),
  ]),
  bind('mode', 'Backspace', 'mode.reset'),
  quiet(bind('mode', 'Delete', 'mode.reset')),
  // The mode's own steps (§10.2).
  bind('mode', 'Ctrl+Z', 'mode.undo'),
  bind('mode', 'Ctrl+Shift+Z', 'mode.redo'),
  bind('mode', 'Tab', 'mode.nextCorner'),
  bind('mode', 'Shift+Tab', 'mode.previousCorner'),
  // + out, − in: `,` `.` are crop mode's straighten in this scope.
  bind('mode', '=', 'mode.edgeOut'),
  bind('mode', '-', 'mode.edgeIn'),
  bind('mode', 'N', 'mode.negative'),
  bind('mode', 'Ctrl+=', 'mode.zoomIn'),
  bind('mode', 'Ctrl+-', 'mode.zoomOut'),
  ...withCoarse(bind('mode', ',', 'mode.straighten', { clockwise: false })),
  ...withCoarse(bind('mode', '.', 'mode.straighten', { clockwise: true })),
  // Another tab cancels it; the sidebar can still be hidden.
  ...DETAIL_TABS.map((tab, i) => quiet(bind('mode', String(i + 1), 'edit.tab', { tab }))),
  quiet(bind('mode', 'Ctrl+B', 'edit.toggleSidebar')),

  // ---- everywhere --------------------------------------------------------------------
  bind('global', ':', 'palette.open'),
  bind('global', 'Ctrl+K', 'palette.open'),
  bind('global', '?', 'shortcuts.toggle'),
  bind('global', 'Esc', 'nav.back'),
  bind('global', 'Ctrl+[', 'nav.up'),
  bind('global', 'Ctrl+L', 'nav.library'),
  bind('global', 'Ctrl+E', 'export.open'),
  bind('scan', 'Ctrl+Shift+E', 'export.frame'),
  bind('global', 'Ctrl+J', 'queue.toggle'),
  // The native menu's on macOS (app/menu.json); the key map's on Windows and Linux.
  bind('global', 'Ctrl+Q', 'app.quit'),
  bind('global', 'Ctrl+I', 'import.open'),
  bind('global', 'Ctrl+,', 'prefs.open'),
  bind('global', 'F1', 'help.open'),
  bind('global', 'Tab', 'focus.next'),
  bind('global', 'Shift+Tab', 'focus.previous'),
  bind('global', 'Ctrl+D', 'view.halfPageDown'),
  bind('global', 'Ctrl+U', 'view.halfPageUp'),
];

/** The user's change to an action's keys (FR-KEY-06): the action is its scope, command and arguments. */
type Override = Pick<KeyOverride, 'scope' | 'command' | 'args' | 'keys'>;

/** Whether `keys` are in the notation (a file edited by hand may hold some that aren't). */
function parses(keys: string): boolean {
  try {
    parseKeys(keys);
    return true;
  } catch {
    return false;
  }
}

/**
 * The user's overrides of `name` as they take effect: each with those of its
 * keys that parse. One left with none is no change: rebinding only ever
 * replaces an action's key (FR-KEY-06), so every action keeps one, and what
 * names it ("press Z to edit") never reads "press  to edit".
 */
const usable = (overrides: readonly KeyOverride[], name: KeyPreset): Override[] =>
  overrides
    .filter((o) => o.preset === name)
    .map((o) => ({ ...o, keys: o.keys.filter(parses) }))
    .filter((o) => o.keys.length > 0);

/**
 * `list` with each overridden action's bindings, the preset's alternates
 * among them, replaced by its own keys, where its first one was.
 */
function applied(list: readonly Binding[], overrides: readonly Override[]): Binding[] {
  if (!overrides.length) return [...list];
  const by = new Map(overrides.map((o) => [actionKey(o), o]));
  const placed = new Set<string>();
  return list.flatMap((b) => {
    const key = actionKey(b);
    const o = by.get(key);
    if (!o) return [b];
    if (placed.has(key)) return [];
    placed.add(key);
    return o.keys.map((keys) => ({ ...b, keys: parseKeys(keys), hint: true }));
  });
}

/** The correction block with the overrides of its + and − keys: one key each. */
const rowsWith = (rows: CorrectionRows, overrides: readonly Override[]): CorrectionRows =>
  rows.map(([k, up, down]) => {
    const key = (command: CorrectionId, now: string) => {
      const o = overrides.find((x) => actionKey(x) === actionKey({ scope: 'edit', command }));
      return o ? o.keys[0] : now;
    };
    return [k, key(correctionCommand(k, 1), up), key(correctionCommand(k, -1), down)] as const;
  });

/**
 * A preset, with the user's overrides applied to its own rows before what
 * they make is made: one correction key is four bindings (plain and coarse
 * in Edit, ignored on a focused control, Review's reminder), and each of
 * the frame's other changes has Review's reminder on its keys in Edit.
 */
function preset(rows: CorrectionRows, frameKeys: Binding[], overrides: readonly Override[] = []): readonly Binding[] {
  const block = rowsWith(rows, overrides);
  const review = applied(REVIEW, overrides);
  const edits = [...blockKeys(block), ...applied(FRAME_EDITS, overrides).map((b) => b.keys)];
  return [
    ...applied(source(frameKeys), overrides),
    ...correctionsOnControls(block),
    ...review,
    ...pointingToEdit(edits, review),
    ...corrections(block),
  ];
}

export function keymapFor(name: KeyPreset, overrides: readonly KeyOverride[] = []): readonly Binding[] {
  const own = usable(overrides, name);
  return name === 'letters'
    ? preset(LETTER_ROWS, [], own)
    : // Letters with the correction block on the keypad, and Num Enter to accept (§7.3).
      preset(NUMPAD_ROWS, [bind('scan', 'NumEnter', 'frame.accept')], own);
}

export const LETTERS = keymapFor('letters');
export const NUMPAD = keymapFor('numpad');

/** The presets as they ship. */
export const KEYMAPS = { letters: LETTERS, numpad: NUMPAD } as const satisfies Record<KeyPreset, readonly Binding[]>;

let made: { name: KeyPreset; overrides: readonly KeyOverride[]; keymap: readonly Binding[] } | null = null;

/** The preset the preferences name, with the user's overrides of it (FR-KEY-06). */
export function activeKeymap(): readonly Binding[] {
  const name = preferences().keys;
  const overrides = useData.getState().keymap;
  if (made?.name !== name || made.overrides !== overrides)
    made = { name, overrides, keymap: keymapFor(name, overrides) };
  return made.keymap;
}
