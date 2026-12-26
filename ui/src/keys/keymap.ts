// Every key binding, in both presets (SPEC §7.2–§7.4): a command's first binding is its primary key.
import type { KeyOverride, KeyPreset, LabControl } from '../backend/contract.gen';
import { PASTE_GROUPS } from '../domain/paste';
import { ARROWS } from '../domain/region';
import { correctionCommand, type CorrectionId } from '../domain/steps';
import { DETAIL_TABS } from '../domain/types';
import type { ArgsTuple, CommandId } from '../commands';
import { preferences, useData } from '../store/data';
import { parseKeys, sameChord, withModifier, type KeySequence, type Modifier } from './chord';
import { isMac } from './platform';
import { REBINDABLE, type Scope } from './scopes';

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

const commandKey = (a: { command: string; args?: unknown }) => `${a.command} ${JSON.stringify(a.args ?? null)}`;

export const actionKey = (a: { scope: string; command: string; args?: unknown }) => `${a.scope} ${commandKey(a)}`;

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

const coarse = (keys: KeySequence): KeySequence => [withModifier(keys[0], COARSE), ...keys.slice(1)];

const withCoarse = (b: Binding): Binding[] => [
  b,
  quiet({ ...b, keys: coarse(b.keys), args: { ...(b.args as object | undefined), coarse: true } }),
];

/** A step and its + and − keys. */
type CorrectionRows = readonly (readonly [LabControl, string, string])[];

/** + on the top row, − on the home row, as Edit's Lab tab lays them out (SPEC §7.2). */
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

const correctionKeys = (rows: CorrectionRows): (readonly [KeySequence, CorrectionId])[] =>
  rows.flatMap(([k, up, down]) => [
    [parseKeys(up), correctionCommand(k, 1)] as const,
    [parseKeys(down), correctionCommand(k, -1)] as const,
  ]);

const corrections = (rows: CorrectionRows): Binding[] =>
  correctionKeys(rows).flatMap(([keys, command]) => withCoarse(bind('edit', keys, command)));

const blockKeys = (rows: CorrectionRows): KeySequence[] =>
  correctionKeys(rows).flatMap(([keys]) => [keys, coarse(keys)]);

const correctionsOnControls = (rows: CorrectionRows): Binding[] =>
  blockKeys(rows).map((k) => quiet(bind('controls', k, 'control.ignore')));

/** In Review a frame's keys say where changes are made (FR-LAB-20), but those Review moves with. */
const pointingToEdit = (keys: readonly KeySequence[], review: readonly Binding[]): Binding[] =>
  keys
    .map((k) => quiet(bind('review', k, 'review.pointToEdit')))
    .filter((b) => !review.some((r) => r.keys.length === 1 && sameChord(r.keys[0], b.keys[0])));

/** Edit's alone: Review changes no frame (FR-LAB-20), so there their keys point to Edit. */
const FRAME_EDITS: readonly Binding[] = [
  bind('edit', 'Ctrl+Shift+Enter', 'frame.applyToRemaining'),
  bind('edit', '=', 'frame.copyPrevious'),
  bind('edit', 'Backspace', 'frame.reset'),
  bind('edit', 'Ctrl+Backspace', 'frame.resetCorrections'),
  // G for grey: C, M and Y from a patch that should be neutral (FR-LAB-18).
  bind('edit', 'G', 'edit.pickNeutral'),
  bind('edit', 'Ctrl+Shift+V', 'frame.pasteChoose'),
  // The frame's own history (FR-LAB-11). The library and the roll page undo theirs.
  bind('edit', 'Ctrl+Z', 'frame.undo'),
  bind('edit', 'Ctrl+Shift+Z', 'frame.redo'),
  bind('edit', 'C', 'edit.crop'),
  bind('edit', 'Shift+C', 'edit.corners'),
  bind('edit', '[', 'edit.rotateLeft'),
  bind('edit', ']', 'edit.rotateRight'),
  bind('edit', 'H', 'edit.flip'),
  bind('edit', 'Shift+H', 'edit.flipScan'),
  bind('edit', 'Shift+]', 'edit.turnScan'),
  // B is the surround's.
  bind('edit', 'Shift+B', 'edit.sampleBase'),
  bind('edit', 'A', 'edit.lockLevels'),
  bind('edit', 'Alt+C', 'edit.detectAgain'),
];

/** A focused slider's or number's keys that start typing its value, and what each types; the keypad's too (FR-KEY-07). */
const TYPED: readonly (readonly [key: string, text: string, hint: boolean])[] = [
  ...Array.from({ length: 10 }, (_, i) => [String(i), String(i), true] as const),
  // Where the top row's digits need Shift (AZERTY).
  ...Array.from({ length: 10 }, (_, i) => [`Shift+${i}`, String(i), false] as const),
  ['.', '.', false],
  ['-', '-', false],
  ...Array.from({ length: 10 }, (_, i) => [`Num${i}`, String(i), false] as const),
  ['NumDecimal', '.', false],
  ['NumSubtract', '-', false],
];

const typing = (): Binding[] =>
  TYPED.map(([keys, text, hint]) => {
    const b = bind('controlNumber', keys, 'control.type', { text });
    return hint ? b : quiet(b);
  });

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
  // Its accepts and skips alone; any other change is Edit's to undo (FR-LAB-20).
  bind('review', 'Ctrl+Z', 'review.undo'),
  bind('review', 'Ctrl+Shift+Z', 'review.redo'),
  bind('review', 'Shift+Left', 'select.previous'),
  bind('review', 'Shift+Right', 'select.next'),
  bind('review', 'Shift+Up', 'select.previousStrip'),
  bind('review', 'Shift+Down', 'select.nextStrip'),
  bind('review', 'Shift+Home', 'select.first'),
  bind('review', 'Shift+End', 'select.last'),
  bind('selection', 'Esc', 'select.clear'),
  bind('review', 'V', 'review.cycleLayout'),
];

/** Help: the Mac's ⌘? (its F1 needs Fn there), F1 elsewhere; the other key works too (FR-HELP-03). */
function helpKeys(): Binding[] {
  const [shown, other] = isMac() ? ['Ctrl+?', 'F1'] : ['F1', 'Ctrl+?'];
  return [bind('global', shown, 'help.open'), quiet(bind('global', other, 'help.open'))];
}

/** All but Review's and the correction block's, the preset's frame keys first so hints show them. */
const source = (frameKeys: Binding[]): readonly Binding[] => [
  bind('controlField', 'Enter', 'control.commit'),
  bind('controlField', 'Esc', 'control.revert'),
  bind('textInput', 'Esc', 'focus.blur'),
  bind('button', 'Enter', 'native.activate'),
  bind('button', 'Space', 'native.activate'),
  bind('buttonLeave', 'Esc', 'focus.blur'),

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
  ...typing(),
  bind('controlLeave', 'Esc', 'control.leave'),

  // Esc is the text field's own.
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

  bind('dialog', 'Esc', 'dialog.close'),
  bind('dialog.keys', '/', 'shortcuts.search'),
  quiet(bind('dialog.keys', 'Ctrl+F', 'shortcuts.search')),
  bind('dialog.keymap', 'Up', 'keymap.previous'),
  bind('dialog.keymap', 'Down', 'keymap.next'),
  bind('dialog.keymap', 'j', 'keymap.next'),
  bind('dialog.keymap', 'k', 'keymap.previous'),
  bind('dialog.keymap', 'Enter', 'keymap.change'),
  bind('dialog.replaceKeys', 'Enter', 'keymap.replace'),
  bind('dialog.keymap', 'Backspace', 'keymap.reset'),
  bind('dialog.keymap', '/', 'keymap.search'),
  quiet(bind('dialog.keymap', 'Ctrl+F', 'keymap.search')),
  bind('dialog.help', 'Up', 'help.previous'),
  bind('dialog.help', 'Down', 'help.next'),
  bind('dialog.help', 'j', 'help.next'),
  bind('dialog.help', 'k', 'help.previous'),
  bind('dialog.help', 'Enter', 'help.run'),
  bind('keymapSearch', 'Up', 'keymap.previous'),
  bind('keymapSearch', 'Down', 'keymap.next'),
  bind('keymapSearch', 'Enter', 'keymap.change'),
  bind('dialog.export', 'Enter', 'export.start'),
  bind('dialog.export', 'N', 'export.notSkipped'),
  bind('dialog.export', 'A', 'export.all'),
  bind('dialog.export', 'S', 'export.toggleSettings'),
  bind('dialog.export', 'F', 'export.switchScope'),
  bind('dialog.queue', 'j', 'queue.next'),
  bind('dialog.queue', 'k', 'queue.previous'),
  bind('dialog.queue', 'Up', 'queue.previous'),
  bind('dialog.queue', 'Down', 'queue.next'),
  bind('dialog.queue', 'Backspace', 'queue.cancel'),
  bind('dialog.queue', 'Enter', 'queue.reveal'),
  bind('dialog.queue', 'R', 'queue.retry'),
  bind('dialog.queue', 'C', 'queue.clear'),
  bind('dialog.quit', 'Enter', 'quit.confirm'),
  bind('failure', 'Enter', 'app.reload'),
  bind('failure', 'C', 'app.copyDiagnostics'),
  bind('failure', 'R', 'help.report'),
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
  ...(['dialog.recipes', 'dialog.presets'] as const).flatMap((scope) => [
    bind(scope, 'Up', 'named.up'),
    bind(scope, 'Down', 'named.down'),
    bind(scope, 'k', 'named.up'),
    bind(scope, 'j', 'named.down'),
    bind(scope, 'Backspace', 'named.delete'),
    bind(scope, 'R', 'named.enter'),
  ]),
  // ↵ uses the selected one, as the roll page's and the Export tab's choices do.
  bind('dialog.recipes', 'Enter', 'recipes.choose'),
  bind('dialog.recipes', 'N', 'recipes.new'),
  bind('dialog.recipes', 'T', 'recipes.take'),
  bind('dialog.presets', 'Enter', 'presets.choose'),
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
  bind('library', 'S', 'library.cycleSort'),
  bind('library', 'f', 'library.toggleFilters'),
  bind('library', 'Shift+L', 'library.locate'),
  // As the roll page's ⇧⌫ takes a scan out of the library.
  bind('library', 'Shift+Backspace', 'library.remove'),
  quiet(bind('library', 'Shift+Delete', 'library.remove')),
  // A deleted variant comes back (§7.4).
  bind('libraryPages', 'Ctrl+Z', 'library.undo'),
  bind('libraryPages', 'Ctrl+Shift+Z', 'library.redo'),

  bind('roll', 'Up', 'roll.up'),
  bind('roll', 'Down', 'roll.down'),
  bind('roll', 'j', 'roll.down'),
  bind('roll', 'k', 'roll.up'),
  bind('roll', 'Enter', 'roll.openVariant'),
  quiet(bind('roll', 'o', 'roll.openVariant')),
  bind('roll', 'P', 'roll.setPick'),
  bind('roll', 'i', 'roll.editFields'),
  bind('roll', 'U', 'roll.changeSetup'),
  bind('roll', 'C', 'roll.focusConversion'),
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

  // ↵ in the import's fields continues; the arrows move the focused group's choice.
  bind('importForm', 'Enter', 'import.next'),
  bind('importChoice', 'Up', 'import.choosePrevious'),
  bind('importChoice', 'Down', 'import.chooseNext'),
  bind('importChoice', 'Left', 'import.choosePrevious'),
  bind('importChoice', 'Right', 'import.chooseNext'),
  bind('import', 'Enter', 'import.next'),
  bind('import', 'Backspace', 'import.back'),
  bind('importFolder', 'F', 'import.chooseFolder'),
  bind('importFolder', 'Left', 'import.previousFolder'),
  bind('importFolder', 'Right', 'import.nextFolder'),
  bind('importFolder', 'h', 'import.previousFolder'),
  bind('importFolder', 'l', 'import.nextFolder'),
  bind('importSetup', 'S', 'import.flipSide'),
  bind('importTurn', 'T', 'import.turnUpsideDown'),
  bind('importRepeat', 'U', 'import.changeSetup'),
  bind('import', 'Up', 'import.choosePrevious'),
  bind('import', 'Down', 'import.chooseNext'),
  bind('import', 'j', 'import.chooseNext'),
  bind('import', 'k', 'import.choosePrevious'),

  ...frameKeys,
  bind('scan', 'Left', 'frame.previous'),
  bind('scan', 'Right', 'frame.next'),
  bind('scan', 'Home', 'frame.first'),
  bind('scan', 'End', 'frame.last'),
  bind('scan', 'N', 'frame.nextUndecided'),
  bind('scan', 'Alt+N', 'frame.nextCheckCrop'),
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
  bind('edit', 'P', 'edit.toggleClipping'),
  bind('edit', 'Ctrl+=', 'view.zoomIn'),
  bind('edit', 'Ctrl+-', 'view.zoomOut'),
  quiet(bind('edit', 'Ctrl+NumAdd', 'view.zoomIn')),
  quiet(bind('edit', 'Ctrl+NumSubtract', 'view.zoomOut')),
  bind('edit', 'Ctrl+0', 'view.zoomFit'),
  bind('edit', 'Ctrl+1', 'view.zoom100'),
  ...ARROWS.flatMap(({ key, dx, dy }) => withCoarse(bind('edit', `Alt+${key}`, 'view.pan', { dx, dy }))),
  bind('edit', 'Ctrl+B', 'edit.toggleSidebar'),
  bind('edit', 'V', 'edit.toggleFilmstrip'),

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
  quiet(bind('mode', 'V', 'edit.toggleFilmstrip')),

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
  ...helpKeys(),
  bind('global', 'Tab', 'focus.next'),
  bind('global', 'Shift+Tab', 'focus.previous'),
  bind('global', 'Ctrl+D', 'view.halfPageDown'),
  bind('global', 'Ctrl+U', 'view.halfPageUp'),
];

/** The user's keys for an action (FR-KEY-06). */
type Override = Pick<KeyOverride, 'scope' | 'command' | 'args' | 'keys'>;

/** A file edited by hand may hold keys that aren't in the notation. */
function parses(keys: string): boolean {
  try {
    parseKeys(keys);
    return true;
  } catch {
    return false;
  }
}

/** One left with no key that parses is no change: every action keeps a key to name it by (FR-KEY-06). */
const usable = (overrides: readonly KeyOverride[], name: KeyPreset): Override[] =>
  overrides
    .filter((o) => o.preset === name)
    .map((o) => ({ ...o, keys: o.keys.filter(parses) }))
    .filter((o) => o.keys.length > 0);

/** Each overridden action's bindings, alternates too, replaced by its own keys where its first one was. */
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

const rowsWith = (rows: CorrectionRows, overrides: readonly Override[]): CorrectionRows =>
  rows.map(([k, up, down]) => {
    const key = (command: CorrectionId, now: string) => {
      const o = overrides.find((x) => actionKey(x) === actionKey({ scope: 'edit', command }));
      return o ? o.keys[0] : now;
    };
    return [k, key(correctionCommand(k, 1), up), key(correctionCommand(k, -1), down)] as const;
  });

/** Overrides apply to the rows before they're expanded: one correction key makes four bindings. */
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
  const own = usable(overrides, name).map((o) => ({ ...o, scope: scopeToday({ ...o, preset: name }) }));
  return name === 'letters'
    ? preset(LETTER_ROWS, [], own)
    : preset(NUMPAD_ROWS, [bind('scan', 'NumEnter', 'frame.accept')], own);
}

export const LETTERS = keymapFor('letters');
export const NUMPAD = keymapFor('numpad');

/** The presets as they ship. */
export const KEYMAPS = { letters: LETTERS, numpad: NUMPAD } as const satisfies Record<KeyPreset, readonly Binding[]>;

function scopesOf(keymap: readonly Binding[]): Map<string, Set<string>> {
  const scopes = new Map<string, Set<string>>();
  for (const b of keymap)
    if (b.hint && REBINDABLE.includes(b.scope))
      scopes.set(commandKey(b), (scopes.get(commandKey(b)) ?? new Set()).add(b.scope));
  return scopes;
}

const SCOPES = { letters: scopesOf(LETTERS), numpad: scopesOf(NUMPAD) };

/** A key the user changed follows its action to the one scope that binds it now; keymap.test.ts lists those bound in several. */
export function scopeToday(o: Pick<KeyOverride, 'preset' | 'scope' | 'command' | 'args'>): string {
  const scopes = SCOPES[o.preset].get(commandKey(o));
  return !scopes || scopes.has(o.scope) || scopes.size > 1 ? o.scope : [...scopes][0];
}

let made: { name: KeyPreset; overrides: readonly KeyOverride[]; mac: boolean; keymap: readonly Binding[] } | null =
  null;

export function activeKeymap(): readonly Binding[] {
  const name = preferences().keys;
  const overrides = useData.getState().keymap;
  const mac = isMac();
  if (made?.name !== name || made.overrides !== overrides || made.mac !== mac)
    made = { name, overrides, mac, keymap: keymapFor(name, overrides) };
  return made.keymap;
}

/** For a component that shows keys: it renders again, in place, when the preset or a key changes. */
export const useKeymap = () => useData(() => activeKeymap());
