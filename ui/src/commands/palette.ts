// The command palette (`:` or Ctrl K, FR-KEY-09): every entry runs a command,
// and only one that would run now. Every command a key reaches where you are
// is in it, as the dispatcher finds it, titled from the registry; the list
// below adds what has no key or a better name, per-roll and per-value
// entries from the current library, each where its scope is in play. With
// no query, only the groups relevant to the page show.
import type { FilterValues, Preferences, RollEntry } from '../backend/contract.gen';
import { FILTER_KEYS, FILTERS, filterOptions, SORT_KEYS, SORTS } from '../domain/library';
import { libraryMonths, type Month } from '../domain/months';
import { isOffline } from '../domain/rolls';
import { SURROUND_KEYS, type Screen } from '../domain/types';
import { runnable } from '../keys/dispatcher';
import type { Binding } from '../keys/keymap';
import { stateScopes, type Scope } from '../keys/scopes';
import { clampIndex } from '../lib/lists';
import { rankings, searchWords } from '../lib/search';
import { useApp, type AppState } from '../store/app';
import { libraryRolls, preferences, useData, type DataState } from '../store/data';
import { defineCommands } from './define';
import { commandTitle, isEnabled, releaseOf, type ArgsOf, type CommandId } from './index';

export interface PaletteItem {
  group: string;
  label: string;
  command: CommandId;
  args?: unknown;
  /** Show the key of this related command as the hint (e.g. `V` toggles the library view). */
  hintFrom?: CommandId;
}

/** An entry listed by hand, and where it's offered: wherever, or where one of `in` is in play. */
interface Listed extends PaletteItem {
  in?: readonly Scope[];
}

/** An entry: titled as its command is, unless `label` says otherwise. */
const item = <C extends CommandId>(
  group: string,
  command: C,
  {
    label = commandTitle(command),
    args,
    hintFrom,
    in: scopes,
  }: { label?: string; args?: ArgsOf<C>; hintFrom?: CommandId; in?: readonly Scope[] } = {},
): Listed => ({
  group,
  label,
  command,
  args,
  hintFrom,
  ...(scopes && { in: scopes }),
});

const CONTEXT: Record<Screen, string[]> = {
  library: ['Go', 'Roll', 'Library', 'Sleeve', 'Sort', 'Filter', 'Edit'],
  roll: ['This roll', 'Go', 'Roll', 'Edit'],
  import: ['Import', 'Go', 'Roll'],
  scan: ['Frame', 'View', 'This roll', 'Go', 'Edit', 'Roll'],
  detail: ['Mode', 'Frame', 'View', 'This roll', 'Go', 'Edit', 'Roll'],
};

/** The group of a command a key reaches, by where the key works. */
const GROUPS: Partial<Record<Scope, string>> = {
  library: 'Library',
  sleeve: 'Sleeve',
  roll: 'This roll',
  import: 'Import',
  selection: 'Frame',
  scan: 'Frame',
  review: 'Frame',
  edit: 'Frame',
  mode: 'Mode',
  global: 'Go',
};

/**
 * Undo and Redo, as the palette names whichever history a key reaches where
 * you are: the frame's in Edit (FR-LAB-11), the mode's in one of its modes,
 * the library's on its pages.
 */
const NAMED: Partial<Record<CommandId, { group: string; label: string }>> = {
  'frame.undo': { group: 'Edit', label: 'Undo' },
  'frame.redo': { group: 'Edit', label: 'Redo' },
  'mode.undo': { group: 'Edit', label: 'Undo' },
  'mode.redo': { group: 'Edit', label: 'Redo' },
  'library.undo': { group: 'Edit', label: 'Undo' },
  'library.redo': { group: 'Edit', label: 'Redo' },
};

/** Keys that aren't the palette's to offer: its own, Esc's, focus and scrolling. */
const NOT_OFFERED: ReadonlySet<CommandId> = new Set([
  'palette.open',
  'nav.back',
  'focus.next',
  'focus.previous',
  'view.halfPageDown',
  'view.halfPageUp',
]);

const SURROUNDS = SURROUND_KEYS;

export interface PaletteContext {
  /** Every roll, as the library lists them. */
  rolls: readonly RollEntry[];
  /** The roll on show. */
  roll: RollEntry | undefined;
  /** Whether the roll on show has a scan offline. */
  offline: boolean;
  /** The values the library's filters can take. */
  values: FilterValues;
  /** The library's months, as it's listed and sorted; null when it isn't sorted by a date. */
  months: Month[] | null;
  /** The scopes a key pressed here would look in: the page's, or a mode's, and `global`. */
  scopes: readonly Scope[];
  /** The bindings whose keys run their command here now, as the dispatcher finds them. */
  runnable: readonly Binding[];
  /** Whether an entry listed by hand would run now. */
  runs: (command: CommandId, args: unknown) => boolean;
  prefs: Preferences;
}

/** Every palette entry for the current library and roll, each one that would run now where you are. */
export function paletteItems(ctx: PaletteContext): PaletteItem[] {
  const extras = listed(ctx).filter(
    (e) => (!e.in || e.in.some((s) => ctx.scopes.includes(s))) && ctx.runs(e.command, e.args),
  );
  const has = (command: CommandId) => extras.some((e) => e.command === command && e.args === undefined);
  return [...extras, ...keyed(ctx.runnable).filter((c) => !has(c.command))];
}

/**
 * Every command a key runs here now without arguments, once. A key held
 * for as long as it acts (`\`) isn't one to run from a list.
 */
function keyed(runnable: readonly Binding[]): PaletteItem[] {
  const seen = new Set<CommandId>();
  const out: PaletteItem[] = [];
  for (const b of runnable) {
    if (b.args !== undefined || seen.has(b.command) || NOT_OFFERED.has(b.command) || releaseOf(b.command)) continue;
    seen.add(b.command);
    const named = NAMED[b.command];
    out.push(named ? item(named.group, b.command, { label: named.label }) : item(GROUPS[b.scope] ?? 'Go', b.command));
  }
  return out;
}

/** The entries listed by hand: what has no key, or reads better than its command's title. */
function listed({ rolls, roll: r, offline, values, months, prefs }: PaletteContext): Listed[] {
  // Review's and Edit's; Edit's alone, as a frame changes only there (FR-LAB-20).
  const onScan = ['scan'] as const;
  const inEdit = ['edit'] as const;
  return [
    item('Go', 'nav.library'),
    item('Go', 'import.open'),
    item('Go', 'export.open'),
    item('Go', 'export.frame', { in: onScan }),
    item('Go', 'queue.toggle'),
    item('Go', 'export.settings'),
    item('Go', 'queue.clear'),
    item('Go', 'app.quit'),
    item('Go', 'app.copyDiagnostics'),
    item('Help', 'help.open'),
    item('Help', 'guide.open'),
    item('Help', 'welcome.open'),
    item('Help', 'whatsNew.open'),
    item('Help', 'help.report'),
    item('Help', 'help.licences'),
    item('Go', 'nav.up'),
    item('Go', 'setups.open'),
    item('Go', 'recipes.open'),
    item('Go', 'presets.open'),
    item('Go', 'presets.saveAs', { label: 'Save the export settings as a preset…' }),
    item('Frame', 'recipes.save', { in: onScan }),
    ...rolls.flatMap((x) => [
      item('Roll', 'scan.open', { label: `Scan ${x.name}`, args: { id: x.id } }),
      item('Roll', 'rollPage.open', { label: `Roll page ${x.name}`, args: { id: x.id } }),
      item('Roll', 'sleeve.open', { label: `Sleeve page ${x.name}`, args: { id: x.id } }),
    ]),
    item('Library', 'library.search', { label: 'Search…' }),
    ...(months ?? []).flatMap((m) =>
      m.key ? [item('Library', 'library.goToMonth', { label: `Go to ${m.label}`, args: { month: m.key } })] : [],
    ),
    item('Library', 'library.setView', {
      label: 'View strips',
      args: { view: 'strips' },
      hintFrom: 'library.toggleView',
    }),
    item('Library', 'library.setView', {
      label: 'View sleeves',
      args: { view: 'sleeve' },
      hintFrom: 'library.toggleView',
    }),
    ...SORT_KEYS.map((sort) =>
      item('Sort', 'library.setSort', { label: `Sort by ${SORTS[sort].toLowerCase()}`, args: { sort } }),
    ),
    ...FILTER_KEYS.flatMap((key) =>
      filterOptions(key, values).map((o) =>
        item('Filter', 'library.filter', {
          label: `Filter ${FILTERS[key].label.toLowerCase()} ${o.phrase ?? o.label}`,
          args: { [key]: o.value },
        }),
      ),
    ),
    item('Filter', 'library.clearFilters'),
    ...SURROUNDS.flatMap((value) => [
      item('View', 'view.setSurround', {
        label: `Review surround ${value}`,
        args: { which: 'review', value },
        hintFrom: 'view.cycleSurround',
      }),
      item('View', 'view.setSurround', {
        label: `Edit surround ${value}`,
        args: { which: 'edit', value },
        hintFrom: 'view.cycleSurround',
      }),
    ]),
    item('View', 'review.open', { label: 'Review roll', hintFrom: 'view.toggleEdit' }),
    item('View', 'edit.open', { label: 'Edit frame', hintFrom: 'view.toggleEdit' }),
    item('View', 'shortcuts.toggle', { label: 'Shortcut sheet' }),
    // Several frames (FR-ROLL-03, FR-GEO-08): selected in Review, changed in Edit.
    item('Frame', 'select.sync', { in: inEdit }),
    item('Frame', 'geometry.toSelection', { in: inEdit }),
    item('Frame', 'geometry.toRoll', { in: inEdit }),
    item('Frame', 'edit.pickNeutral', { in: inEdit }),
    item('Frame', 'edit.sampleBase', { in: inEdit }),
    item('Frame', 'edit.resetColour', { in: inEdit }),
    // A mode keeps the sidebar's key.
    item('Frame', 'edit.toggleSidebar', { label: 'Hide or show the sidebar', in: ['edit', 'mode'] }),
    item('Preferences', 'prefs.open'),
    item('Preferences', 'keymap.open'),
    item('Preferences', 'keymap.export'),
    item('Preferences', 'keymap.import'),
    // Only found by searching: no page lists them on its own.
    item('Preferences', 'prefs.setKeys', { label: 'Use the Letters keys', args: { keys: 'letters' } }),
    item('Preferences', 'prefs.setKeys', { label: 'Use the Numpad keys', args: { keys: 'numpad' } }),
    item('Preferences', 'prefs.invertDensity', {
      label: prefs.steps.invertDensity ? 'Density keys: +D darkens' : 'Density keys: +D lightens',
    }),
    item('Preferences', 'prefs.invertColor', {
      label: prefs.steps.invertColor ? 'Colour keys: +C adds cyan' : 'Colour keys: +C removes cyan',
    }),
    ...(r
      ? [
          item('This roll', 'roll.newScan', { label: `New scan of ${r.name}…` }),
          item('This roll', 'roll.newVariant', { label: `Duplicate the selected variant of ${r.name}` }),
          item('This roll', 'roll.newVariantFromAuto', { label: `New variant of ${r.name} from auto` }),
          item('This roll', 'roll.deleteVariant', { label: 'Delete selected variant…' }),
          item('This roll', 'roll.edit', { label: `Edit ${r.name}`, args: { id: r.id }, hintFrom: 'roll.editFields' }),
          item('This roll', 'roll.remove', { label: `Remove ${r.name} from library…`, args: { id: r.id } }),
          item('This roll', 'roll.bringBack', { label: 'Bring back the selected scan’s earlier settings…' }),
          ...(offline
            ? [item('This roll', 'roll.locate', { label: `Locate drive for ${r.name}…`, args: { id: r.id } })]
            : []),
        ]
      : []),
  ];
}

/** With a query, the entries matching every word, best first; without one, this page's groups in order. */
export function filterPalette(all: PaletteItem[], q: string, screen: Screen): PaletteItem[] {
  if (q.trim()) return searchWords(all, q, [(c) => c.label, (c) => c.group], rankings.ACRONYM);
  const ctx = CONTEXT[screen];
  return all.filter((c) => ctx.includes(c.group)).sort((x, y) => ctx.indexOf(x.group) - ctx.indexOf(y.group));
}

type PaletteData = Pick<DataState, 'rolls' | 'order' | 'offline' | 'view' | 'preferences'>;

type PaletteFor = Pick<AppState, 'rollId' | 'screen' | 'mode' | 'sleeveOpen' | 'selection' | 'query'>;

/** What the palette is made from now: the library, where you are, and what would run there. */
export function paletteContext(st: PaletteFor, d: PaletteData): PaletteContext {
  const roll = (st.rollId ? d.rolls[st.rollId] : undefined) ?? d.rolls[d.order[0]];
  // The palette takes the place of any overlay: the page's, or its mode's.
  const scopes = stateScopes({ ...st, overlay: null });
  return {
    rolls: d.order.map((id) => d.rolls[id]),
    roll,
    offline: !!roll && isOffline(roll, d.offline),
    values: d.view?.values ?? { stocks: [], cameras: [], years: [] },
    months: libraryMonths(libraryRolls(d), st.query.sort),
    scopes,
    runnable: runnable(scopes),
    runs: isEnabled,
    prefs: preferences(d),
  };
}

/** What the palette lists right now. */
export const visiblePalette = (st: AppState) =>
  filterPalette(paletteItems(paletteContext(st, useData.getState())), st.palette.q, st.screen);

const s = () => useApp.getState();
const move = (d: number) => {
  const n = visiblePalette(s()).length;
  s().setPaletteHi(clampIndex(Math.min(s().palette.hi, n - 1) + d, n));
};

export const paletteCommands = defineCommands({
  'palette.next': { title: 'Next item in palette', run: () => move(1) },
  'palette.previous': { title: 'Previous item in palette', run: () => move(-1) },
  'palette.close': { title: 'Close palette', run: () => s().closePalette() },
  'palette.run': {
    title: 'Run the highlighted command',
    run: (_: void, ctx) => {
      const list = visiblePalette(s());
      const chosen = list[Math.min(s().palette.hi, list.length - 1)];
      s().closePalette();
      // After the palette closes, so focus and overlays settle first.
      if (chosen) setTimeout(() => ctx.run(chosen.command, chosen.args), 0);
    },
  },
});
