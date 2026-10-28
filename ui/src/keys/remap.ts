// Remapping (FR-KEY-06): which actions can be rebound, why a key can't be
// an action's, and the user's overrides changed. The rules are the key
// map's; the core keeps the overrides as they are (keymap.json).
import type { KeyOverride, KeyPreset } from '../backend/contract.gen';
import { commandTitle, type CommandId } from '../commands';
import { ARROWS } from '../domain/region';
import {
  chordNotation,
  formatKeys,
  keyCaps,
  holds,
  modifierCap,
  parseKeys,
  sameChord,
  type Chord,
  type KeySequence,
} from './chord';
import { CLIPBOARD } from './clipboardKeys';
import { COARSE, keymapFor, type Binding } from './keymap';
import { MENU_COMMANDS, MENU_KEYS } from './menuKeys';
import { SCOPES, screenScopes, type Scope } from './scopes';
import { shortcutSheet } from './sheet';

/** An action: a command, its arguments, and the scope its keys work in. */
export interface Action {
  scope: Scope;
  command: CommandId;
  args?: unknown;
}

const DIALOGS = SCOPES.filter((s) => s.startsWith('dialog.'));

/**
 * The scopes whose keys can be rebound: the pages', a mode's, the sleeve
 * page's, the dialogs' and everywhere's. A focused control's (FR-KEY-07), a
 * picker's, the palette's and text fields' keys are those components' own;
 * the Keys dialog's stay put, so no change can lock it.
 */
const REBINDABLE: readonly Scope[] = [
  'global',
  'library',
  'roll',
  'import',
  'sleeve',
  'scan',
  'review',
  'edit',
  'mode',
  ...DIALOGS.filter((d) => d !== 'dialog.keymap'),
];

/** Every chain of scopes a key is looked up in, a focused element's aside (scopes.ts). */
const CHAINS: readonly (readonly Scope[])[] = [
  ...(['library', 'roll', 'import', 'scan', 'detail'] as const).map(screenScopes),
  ['mode', 'global'],
  ['sleeve', 'global'],
  ...DIALOGS.map((d) => [d, 'dialog', 'global'] as const),
];

/** Bindings the correction block makes that give way to a real one: Review's reminder, a focused control's silence. */
const YIELDING: ReadonlySet<CommandId> = new Set(['review.pointToEdit', 'control.ignore']);

const same = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
const sameAction = (a: Action, b: Action) => a.scope === b.scope && a.command === b.command && same(a.args, b.args);
export const actionOf = (b: Binding): Action => ({ scope: b.scope, command: b.command, args: b.args });

/** The same keys, or one starting the other ("g" and "g g"). */
const collide = (a: KeySequence, b: KeySequence) => a.slice(0, b.length).every((c, i) => !b[i] || sameChord(c, b[i]));

/** Whether keys in these scopes are looked up together: in one chain. */
const meet = (a: Scope, b: Scope) => a === b || CHAINS.some((c) => c.includes(a) && c.includes(b));

/** The actions a key map's keys can be rebound for, in its order, each with its keys. */
export function rebindable(keymap: readonly Binding[]): { action: Action; keys: KeySequence[] }[] {
  const out: { action: Action; keys: KeySequence[] }[] = [];
  for (const b of keymap) {
    if (!REBINDABLE.includes(b.scope) || YIELDING.has(b.command)) continue;
    const found = out.find((a) => sameAction(a.action, actionOf(b)));
    if (found) {
      if (b.hint) found.keys.push(b.keys);
    } else if (b.hint) out.push({ action: actionOf(b), keys: [b.keys] });
  }
  return out;
}

/** Why a key can't be an action's. */
export type Refusal =
  | { type: 'taken'; by: Action }
  | { type: 'menu'; item: string }
  | { type: 'clipboard' }
  /** A correction's key held with COARSE is its coarse step (§5.2). */
  | { type: 'coarse' }
  /** The notation has no name for the key. */
  | { type: 'unnamed' };

const isCorrection = (a: Action) => a.scope === 'edit' && a.command.startsWith('lab.');

/** Why `keys` can't be `action`'s in `keymap`, if they can't (FR-KEY-06). */
export function refusal(keymap: readonly Binding[], action: Action, keys: KeySequence): Refusal | null {
  const [first] = keys;
  // The clipboard's first: Copy and Paste are the menu's too.
  if (keys.length === 1 && Object.values(CLIPBOARD).some((k) => sameChord(parseKeys(k)[0], first)))
    return { type: 'clipboard' };
  for (const [item, menuKeys] of Object.entries(MENU_KEYS))
    if (MENU_COMMANDS[item] !== action.command && keys.length === 1 && sameChord(parseKeys(menuKeys)[0], first))
      return { type: 'menu', item };
  if (isCorrection(action) && (keys.length > 1 || holds(first, COARSE))) return { type: 'coarse' };
  const [by] = clashes(keymap, action, keys);
  return by ? { type: 'taken', by: actionOf(by) } : null;
}

/**
 * The bindings `keys` would clash with as `action`'s: another action's,
 * on the same keys or one starting the other, where a key is looked up in
 * both. The presets' own clashes are the ones keymap.test.ts lists.
 */
export const clashes = (keymap: readonly Binding[], action: Action, keys: KeySequence): Binding[] =>
  keymap.filter(
    (b) =>
      !YIELDING.has(b.command) &&
      !sameAction(actionOf(b), action) &&
      meet(b.scope, action.scope) &&
      collide(b.keys, keys),
  );

/** `overrides` with `action`'s keys in `preset` set to `keys`: none left when they are the preset's own. */
export function withKeys(
  overrides: readonly KeyOverride[],
  preset: KeyPreset,
  action: Action,
  keys: readonly string[],
): KeyOverride[] {
  const others = overrides.filter((o) => !(o.preset === preset && sameAction(asAction(o), action)));
  if (shipped(preset, action, keys.map(parseKeys))) return others;
  return [
    ...others,
    {
      preset,
      scope: action.scope,
      command: action.command,
      ...(action.args === undefined ? {} : { args: action.args as never }),
      keys: [...keys],
    },
  ];
}

/** `overrides` with `action`'s back to the preset's keys (null: every action's). */
export const withPresetKeys = (
  overrides: readonly KeyOverride[],
  preset: KeyPreset,
  action: Action | null,
): KeyOverride[] =>
  overrides.filter((o) => o.preset !== preset || (action !== null && !sameAction(asAction(o), action)));

const asAction = (o: KeyOverride): Action => ({
  scope: o.scope as Scope,
  command: o.command as CommandId,
  args: o.args,
});

const sameKeys = (a: readonly KeySequence[], b: readonly KeySequence[]) =>
  a.length === b.length && a.every((s, i) => s.length === b[i].length && s.every((c, j) => sameChord(c, b[i][j])));

/** A chord pressed to be an action's key, in the notation: null for one it has no name for. */
export const captured = (c: Chord): string | null => chordNotation(c);

/**
 * What of a key map read from a file this app can take: for actions it has,
 * with keys that parse and that clash with nothing, each checked on the
 * ones taken before it. The rest are skipped, to say so.
 */
export function importable(read: readonly KeyOverride[]): { kept: KeyOverride[]; skipped: KeyOverride[] } {
  const kept: KeyOverride[] = [];
  const skipped: KeyOverride[] = [];
  for (const o of read) {
    const keymap = keymapFor(o.preset, kept);
    const action = rebindable(keymapFor(o.preset)).find((a) => sameAction(a.action, asAction(o)))?.action;
    let keys: KeySequence[] | null;
    try {
      keys = o.keys.map(parseKeys);
    } catch {
      keys = null;
    }
    const ok =
      action &&
      keys &&
      keys.every((k) => refusal(keymap, action, k) === null) &&
      new Set(o.keys).size === o.keys.length;
    (ok ? kept : skipped).push(o);
  }
  return { kept, skipped };
}

/** An action's name for the user: its command's title, what its arguments say, and where its keys work. */
function actionLabel(a: Action): string {
  const args = a.args && typeof a.args === 'object' ? argsText(a.args as Record<string, unknown>) : '';
  return args ? `${commandTitle(a.command)} ${args}` : commandTitle(a.command);
}

function argsText(args: Record<string, unknown>): string {
  const words: string[] = [];
  // An arrow's move or pan: the way it points, as its edge is named.
  if ('dx' in args || 'dy' in args)
    words.push(ARROWS.find((a) => a.dx === (args.dx ?? 0) && a.dy === (args.dy ?? 0))?.edge ?? '');
  if (typeof args.edge === 'string') words.push(`${args.edge} edge ${args.out ? 'out' : 'in'}`);
  if (typeof args.clockwise === 'boolean') words.push(args.clockwise ? 'clockwise' : 'anticlockwise');
  if (args.coarse) words.push('far');
  for (const k of ['tab', 'group', 'view', 'keys'] as const)
    if (typeof args[k] === 'string') words.push(args[k] as string);
  return words.filter(Boolean).join(', ');
}

/** Where an action's keys work, for the user. */
const SCOPE_NAMES: Partial<Record<Scope, string>> = {
  global: 'everywhere',
  library: 'library',
  roll: 'roll page',
  import: 'import',
  sleeve: 'sleeve page',
  scan: 'Review and Edit',
  review: 'Review',
  edit: 'Edit',
  mode: 'a mode in Edit',
  'dialog.export': 'the Export dialog',
  'dialog.queue': 'the export queue',
  'dialog.keys': 'the shortcut sheet',
  'dialog.quit': 'Quit while exporting',
  'dialog.update': 'An update',
  'dialog.remove': 'Remove from library',
  'dialog.delVar': 'Delete variant',
  'dialog.removeScan': 'Remove scan',
  'dialog.startOver': 'Start over',
  'dialog.setups': 'the setup library',
  'dialog.confirmSetup': 'Use this setup',
  'dialog.recipes': 'the recipe library',
  'dialog.presets': 'the export presets',
  'dialog.relinkNotice': 'Relinked',
  'dialog.relinkError': 'Not this scan',
  'dialog.paste': 'Paste settings',
  'dialog.help': 'Help',
};

const scopeName = (s: Scope) => SCOPE_NAMES[s] ?? (s.startsWith('dialog.') ? 'a dialog' : s);

/** A row of the Keys dialog: an action, its keys now, and whether they're the user's. */
export interface KeyRow {
  action: Action;
  label: string;
  where: string;
  /** Its keys' caps, a list per key. */
  caps: string[][];
  /** The user's keys, not the preset's: those are `presetCaps`. */
  changed: boolean;
  presetCaps: string[][];
}

export interface KeyGroup {
  title: string;
  rows: KeyRow[];
}

/**
 * The Keys dialog's list for a preset: every action that can be rebound,
 * grouped as the shortcut sheet groups them (the rest under OTHER), each
 * matching every word of `query` in its name, where it works, or its keys.
 */
export function keyGroups(name: KeyPreset, overrides: readonly KeyOverride[], query = ''): KeyGroup[] {
  const sheet = shortcutSheet();
  const groupOf = (a: Action) =>
    sheet.find((g) => g.rows.some((r) => r.commands?.includes(a.command)))?.title ?? 'OTHER';
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const groups = new Map<string, KeyRow[]>([...sheet.map((g) => [g.title, []] as [string, KeyRow[]]), ['OTHER', []]]);
  const preset = rebindable(keymapFor(name));
  for (const { action, keys } of rebindable(keymapFor(name, overrides))) {
    const row: KeyRow = {
      action,
      label: actionLabel(action),
      where: scopeName(action.scope),
      caps: keys.map(keyCaps),
      changed: overrides.some((o) => o.preset === name && sameAction(asAction(o), action)),
      presetCaps: preset.find((a) => sameAction(a.action, action))?.keys.map(keyCaps) ?? [],
    };
    const caps = row.caps.flat();
    const texts = [row.label, row.where, caps.join(' '), caps.join('')].map((t) => t.toLowerCase());
    if (words.every((w) => texts.some((t) => t.includes(w)))) groups.get(groupOf(action))!.push(row);
  }
  return [...groups].filter(([, rows]) => rows.length).map(([title, rows]) => ({ title, rows }));
}

/** Whether `keys` are the action's keys as `name` ships them: setting them is going back to the preset. */
export function shipped(name: KeyPreset, action: Action, keys: readonly KeySequence[]): boolean {
  const own = rebindable(keymapFor(name)).find((a) => sameAction(a.action, action));
  return !!own && sameKeys(own.keys, keys);
}

/** The menu's items, as macOS names them. */
const MENU_ITEMS: Readonly<Record<string, string>> = {
  hide: 'Hide Halid',
  hideOthers: 'Hide Others',
  quit: 'Quit',
  cut: 'Cut',
  copy: 'Copy',
  paste: 'Paste',
  selectAll: 'Select All',
  minimize: 'Minimize',
  closeWindow: 'Close Window',
};

/** Why a key couldn't be taken, in words. */
export function refusalText(r: Refusal, keys: KeySequence | null): string {
  const k = keys ? formatKeys(keys) : 'That key';
  switch (r.type) {
    case 'taken':
      return `${k} is taken: ${actionLabel(r.by)} (${scopeName(r.by.scope)})`;
    case 'menu':
      return `${k} is the menu’s ${MENU_ITEMS[r.item] ?? r.item}`;
    case 'clipboard':
      return `${k} is the clipboard’s Copy or Paste`;
    case 'coarse':
      return `${modifierCap(COARSE)} with a correction key is its coarse step: choose a key without it`;
    case 'unnamed':
      return 'That key can’t be used';
  }
}
