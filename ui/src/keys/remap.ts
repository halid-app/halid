// Remapping (FR-KEY-06): the rules are the key map's; the core keeps the overrides as they are.
import type { KeyOverride, KeyPreset } from '../backend/contract.gen';
import { commandTitle, type CommandId } from '../commands';
import { ARROWS } from '../domain/region';
import { matchesWords } from '../lib/search';
import { OVERLAY_IDS, overlayName } from '../store/overlays';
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
import { actionKey, actionOf, COARSE, keymapFor, type Action, type Binding } from './keymap';
import { MENU_COMMANDS, MENU_ITEMS } from './menuKeys';
import { DIALOG_SCOPES, IMPORT_SCOPES, STATE_CHAINS, type Scope } from './scopes';
import { shortcutSheet } from './sheet';

/** Not the components' own keys (FR-KEY-07), nor the Keys dialog's, so no change can lock it. */
const REBINDABLE: readonly Scope[] = [
  'global',
  'library',
  'roll',
  'libraryPages',
  ...IMPORT_SCOPES,
  'sleeve',
  'selection',
  'scan',
  'review',
  'edit',
  'mode',
  ...DIALOG_SCOPES.filter((d) => d !== 'dialog.keymap' && d !== 'dialog.replaceKeys'),
];

/** Bindings the key map makes that give way to a real one: Review's reminder to edit in Edit, a focused control's silence. */
const YIELDING: ReadonlySet<CommandId> = new Set(['review.pointToEdit', 'control.ignore']);

const sameAction = (a: Action | KeyOverride, b: Action | KeyOverride) => actionKey(a) === actionKey(b);

/** The same keys, or one starting the other ("g" and "g g"). */
const collide = (a: KeySequence, b: KeySequence) => a.slice(0, b.length).every((c, i) => !b[i] || sameChord(c, b[i]));

/** Whether keys in these scopes are looked up together: in one chain (a focused element's aside). */
const meet = (a: Scope, b: Scope) => a === b || STATE_CHAINS.some((c) => c.includes(a) && c.includes(b));

export function rebindable(keymap: readonly Binding[]): { action: Action; keys: KeySequence[] }[] {
  const out: { action: Action; keys: KeySequence[] }[] = [];
  for (const b of keymap) {
    if (!REBINDABLE.includes(b.scope) || YIELDING.has(b.command)) continue;
    const found = out.find((a) => sameAction(a.action, b));
    if (found) {
      if (b.hint) found.keys.push(b.keys);
    } else if (b.hint) out.push({ action: actionOf(b), keys: [b.keys] });
  }
  return out;
}

export type Refusal =
  | { type: 'taken'; by: Action }
  | { type: 'menu'; item: string }
  | { type: 'clipboard' }
  /** A correction's key held with COARSE is its coarse step (§5.2). */
  | { type: 'coarse' }
  /** The notation has no name for the key. */
  | { type: 'unnamed' };

const isCorrection = (a: Action) => a.scope === 'edit' && a.command.startsWith('lab.');

export function refusal(keymap: readonly Binding[], action: Action, keys: KeySequence): Refusal | null {
  const [first] = keys;
  // The clipboard's first: Copy and Paste are the menu's too.
  if (keys.length === 1 && Object.values(CLIPBOARD).some((k) => sameChord(parseKeys(k)[0], first)))
    return { type: 'clipboard' };
  for (const [item, menu] of Object.entries(MENU_ITEMS))
    if (MENU_COMMANDS[item] !== action.command && keys.length === 1 && sameChord(parseKeys(menu.keys)[0], first))
      return { type: 'menu', item };
  if (isCorrection(action) && (keys.length > 1 || holds(first, COARSE))) return { type: 'coarse' };
  const [by] = clashes(keymap, action, keys);
  return by ? { type: 'taken', by: actionOf(by) } : null;
}

/** The presets' own clashes are the ones keymap.test.ts lists. */
export const clashes = (keymap: readonly Binding[], action: Action, keys: KeySequence): Binding[] =>
  keymap.filter(
    (b) => !YIELDING.has(b.command) && !sameAction(b, action) && meet(b.scope, action.scope) && collide(b.keys, keys),
  );

/** None left when they are the preset's own. */
export function withKeys(
  overrides: readonly KeyOverride[],
  preset: KeyPreset,
  action: Action,
  keys: readonly string[],
): KeyOverride[] {
  const others = overrides.filter((o) => !(o.preset === preset && sameAction(o, action)));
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

/** `null`: every action's. */
export const withPresetKeys = (
  overrides: readonly KeyOverride[],
  preset: KeyPreset,
  action: Action | null,
): KeyOverride[] => overrides.filter((o) => o.preset !== preset || (action !== null && !sameAction(o, action)));

const sameKeys = (a: readonly KeySequence[], b: readonly KeySequence[]) =>
  a.length === b.length && a.every((s, i) => s.length === b[i].length && s.every((c, j) => sameChord(c, b[i][j])));

export const captured = (c: Chord): string | null => chordNotation(c);

/** Each checked on the ones taken before it; the rest are skipped, to say so. */
export function importable(read: readonly KeyOverride[]): { kept: KeyOverride[]; skipped: KeyOverride[] } {
  const kept: KeyOverride[] = [];
  const skipped: KeyOverride[] = [];
  for (const o of read) {
    const keymap = keymapFor(o.preset, kept);
    const action = rebindable(keymapFor(o.preset)).find((a) => sameAction(a.action, o))?.action;
    let keys: KeySequence[] | null;
    try {
      keys = o.keys.map(parseKeys);
    } catch {
      keys = null;
    }
    const ok =
      action &&
      keys &&
      keys.length > 0 &&
      keys.every((k) => refusal(keymap, action, k) === null) &&
      new Set(o.keys).size === o.keys.length;
    (ok ? kept : skipped).push(o);
  }
  return { kept, skipped };
}

/** "Accept ⌘Y": a change an import left out, by its action's name where this version has it. */
function overrideText(o: KeyOverride): string {
  const action = rebindable(keymapFor(o.preset)).find((a) => sameAction(a.action, o))?.action;
  const keys = o.keys.map((k) => {
    try {
      return formatKeys(parseKeys(k));
    } catch {
      return k;
    }
  });
  return `${action ? actionLabel(action) : o.command} ${keys.join(' / ')}`;
}

/** Up to three by name, then how many more. */
export function overridesText(os: readonly KeyOverride[]): string {
  const named = os.slice(0, 3).map(overrideText);
  return os.length > 3 ? `${named.join(', ')} and ${os.length - 3} more` : named.join(', ');
}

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

const SCOPE_NAMES: Partial<Record<Scope, string>> = {
  global: 'everywhere',
  library: 'library',
  roll: 'roll page',
  libraryPages: 'library, sleeve page and roll page',
  ...Object.fromEntries(IMPORT_SCOPES.map((s) => [s, 'import'])),
  sleeve: 'sleeve page',
  selection: 'Review, several frames selected',
  scan: 'Review and Edit',
  review: 'Review',
  edit: 'Edit',
  mode: 'a mode in Edit',
  failure: 'the page that says Halid hit a problem',
  ...Object.fromEntries(OVERLAY_IDS.map((o) => [`dialog.${o}`, overlayName(o)])),
};

const scopeName = (s: Scope) => SCOPE_NAMES[s] ?? s;

const PLACES = new Set(Object.values(SCOPE_NAMES).map((n) => n.toLowerCase()));

/** The one place a group's title names, which its rows then needn't say: Edit in CORRECTIONS · EDIT. */
const placeOf = (title: string) => {
  const places = title.split(' · ').filter((part) => PLACES.has(part.toLowerCase()));
  return places.length === 1 ? places[0].toLowerCase() : null;
};

export interface KeyRow {
  action: Action;
  label: string;
  /** Where its keys work; empty where the group's title says it. */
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

/** A place as a group's title: "RECIPE LIBRARY". */
const placeTitle = (where: string) => where.replace(/^the /, '').toUpperCase();

/** Grouped as the shortcut sheet groups them; the rest by where they work, a place with one action under OTHER. */
export function keyGroups(name: KeyPreset, overrides: readonly KeyOverride[], query = ''): KeyGroup[] {
  const sheet = shortcutSheet();
  const listed = (a: Action) => sheet.find((g) => g.rows.some((r) => r.commands?.includes(a.command)))?.title;
  const preset = rebindable(keymapFor(name));
  const rows = rebindable(keymapFor(name, overrides)).map(({ action, keys }): KeyRow => ({
    action,
    label: actionLabel(action),
    where: scopeName(action.scope),
    caps: keys.map(keyCaps),
    changed: overrides.some((o) => o.preset === name && sameAction(o, action)),
    presetCaps: preset.find((a) => sameAction(a.action, action))?.keys.map(keyCaps) ?? [],
  }));
  // Counted before the search, so a row never changes group as the query does.
  const unlisted = rows.filter((r) => !listed(r.action)).map((r) => r.where);
  const groupOf = (r: KeyRow) => {
    const title = listed(r.action) ?? placeTitle(r.where);
    const own = sheet.some((g) => g.title === title) || unlisted.filter((w) => w === r.where).length > 1;
    return own ? title : 'OTHER';
  };
  const matches = matchesWords(query);
  const groups = new Map<string, KeyRow[]>(sheet.map((g) => [g.title, []]));
  for (const row of rows) {
    const caps = row.caps.flat();
    if (!matches(row.label, row.where, caps.join(' '), caps.join(''))) continue;
    const title = groupOf(row);
    groups.set(title, [...(groups.get(title) ?? []), row]);
  }
  return [...groups]
    .filter(([, rows]) => rows.length)
    .sort(([a], [b]) => Number(a === 'OTHER') - Number(b === 'OTHER'))
    .map(([title, rows]) => {
      const place = placeOf(title);
      const said = (r: KeyRow) => r.where.toLowerCase() === place || placeTitle(r.where) === title;
      return { title, rows: rows.map((r) => (said(r) ? { ...r, where: '' } : r)) };
    });
}

/** Setting them is going back to the preset. */
export function shipped(name: KeyPreset, action: Action, keys: readonly KeySequence[]): boolean {
  const own = rebindable(keymapFor(name)).find((a) => sameAction(a.action, action));
  return !!own && sameKeys(own.keys, keys);
}

export function refusalText(r: Refusal, keys: KeySequence | null): string {
  const k = keys ? formatKeys(keys) : 'That key';
  switch (r.type) {
    case 'taken':
      return `${k} is taken: ${actionLabel(r.by)} (${scopeName(r.by.scope)})`;
    case 'menu':
      return `${k} is the menu’s ${MENU_ITEMS[r.item]?.title ?? r.item}`;
    case 'clipboard':
      return `${k} is the clipboard’s Copy or Paste`;
    case 'coarse':
      return `${modifierCap(COARSE)} with a correction key is its coarse step: choose a key without it`;
    case 'unnamed':
      return 'That key can’t be used';
  }
}
