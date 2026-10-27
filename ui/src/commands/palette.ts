// The command palette (`:` or Ctrl K, FR-KEY-09): every entry runs a command.
// Every command a key reaches where you are is in it, titled from the
// registry; the list below adds what has no key or a better name, per-roll
// and per-value entries from the current library. With no query, only the
// groups relevant to the page show.
import type { FilterValues, Preferences, RollEntry } from '../backend/contract.gen';
import { FILTER_KEYS, FILTERS, filterOptions, SORT_KEYS, SORTS } from '../domain/library';
import { isOffline } from '../domain/rolls';
import type { Screen, Surround } from '../domain/types';
import { resolve } from '../keys/dispatcher';
import { activeKeymap } from '../keys/keymap';
import { stateScopes, type Scope } from '../keys/scopes';
import { rankings, searchWords } from '../lib/search';
import { useApp, type AppState } from '../store/app';
import { preferences, useData, type DataState } from '../store/data';
import { defineCommands } from './define';
import { commandTitle, releaseOf, type ArgsOf, type CommandId } from './index';

export interface PaletteItem {
  group: string;
  label: string;
  command: CommandId;
  args?: unknown;
  /** Show the key of this related command as the hint (e.g. `V` toggles the library view). */
  hintFrom?: CommandId;
}

const item = <C extends CommandId>(
  group: string,
  label: string,
  command: C,
  args?: ArgsOf<C>,
  hintFrom?: CommandId,
): PaletteItem => ({
  group,
  label,
  command,
  args,
  hintFrom,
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
  scan: 'Frame',
  review: 'Frame',
  edit: 'Frame',
  mode: 'Mode',
  global: 'Go',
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

const SURROUNDS: Surround[] = ['black', 'dark', 'mid'];

export interface PaletteContext {
  /** Every roll, as the library lists them. */
  rolls: readonly RollEntry[];
  /** The roll on show. */
  roll: RollEntry | undefined;
  /** Whether the roll on show has a scan offline. */
  offline: boolean;
  /** The values the library's filters can take. */
  values: FilterValues;
  screen: Screen;
  /** The scopes a key pressed here would look in: the page's, or a mode's, and `global`. */
  scopes: readonly Scope[];
  prefs: Preferences;
}

/** Every palette entry for the current library and roll. */
export function paletteItems(ctx: PaletteContext): PaletteItem[] {
  const extras = listed(ctx);
  const has = (command: CommandId) => extras.some((e) => e.command === command && e.args === undefined);
  return [...extras, ...keyed(ctx.scopes).filter((c) => !has(c.command))];
}

/**
 * Every command a key reaches in `scopes` without arguments, now: its key
 * runs it there, as the dispatcher finds it (not shadowed, and enabled). A
 * key held for as long as it acts (`\`) isn't one to run from a list.
 */
function keyed(scopes: readonly Scope[]): PaletteItem[] {
  const seen = new Set<CommandId>();
  const out: PaletteItem[] = [];
  for (const b of activeKeymap()) {
    if (!b.hint || b.args !== undefined || seen.has(b.command) || NOT_OFFERED.has(b.command)) continue;
    const found = resolve([...b.keys], scopes);
    if (found?.kind !== 'run' || found.binding !== b || releaseOf(b.command)) continue;
    seen.add(b.command);
    out.push(item(GROUPS[b.scope] ?? 'Go', commandTitle(b.command), b.command));
  }
  return out;
}

/** The entries listed by hand: what has no key, or reads better than its command's title. */
function listed({ rolls, roll: r, offline, values, screen, prefs }: PaletteContext): PaletteItem[] {
  // Undo is the frame's in Review and Edit, the library's elsewhere (FR-LAB-11).
  const onScan = screen === 'scan' || screen === 'detail';
  return [
    item('Go', 'Library', 'nav.library'),
    item('Go', 'Import a roll…', 'import.open'),
    item('Go', 'Export…', 'export.open'),
    ...(onScan ? [item('Go', 'Export this frame…', 'export.frame')] : []),
    item('Go', 'Export queue', 'queue.toggle'),
    item('Go', 'Export settings…', 'export.settings'),
    item('Go', 'Clear finished exports', 'queue.clear'),
    item('Go', 'Quit', 'app.quit'),
    item('Go', 'Copy diagnostics', 'app.copyDiagnostics'),
    item('Help', 'Help', 'help.open'),
    item('Help', 'Flat-field guide', 'guide.open'),
    item('Help', 'Welcome', 'welcome.open'),
    item('Help', 'What’s new', 'whatsNew.open'),
    item('Help', 'Report a problem…', 'help.report'),
    item('Help', 'Third-party licences', 'help.licences'),
    item('Go', 'Back one level', 'nav.up'),
    item('Go', 'Scan-setup library', 'setups.open'),
    item('Go', 'Recipes', 'recipes.open'),
    item('Go', 'Export presets', 'presets.open'),
    item('Go', 'Save the export settings as a preset…', 'presets.saveAs'),
    ...(onScan ? [item('Frame', 'Save steps as a recipe…', 'recipes.save')] : []),
    ...rolls.flatMap((x) => [
      item('Roll', `Scan ${x.name}`, 'scan.open', { id: x.id }),
      item('Roll', `Roll page ${x.name}`, 'rollPage.open', { id: x.id }),
      item('Roll', `Sleeve page ${x.name}`, 'sleeve.open', { id: x.id }),
    ]),
    item('Library', 'Search…', 'library.search'),
    item('Library', 'View strips', 'library.setView', { view: 'strips' }, 'library.toggleView'),
    item('Library', 'View sleeves', 'library.setView', { view: 'sleeve' }, 'library.toggleView'),
    ...SORT_KEYS.map((sort) => item('Sort', `Sort by ${SORTS[sort].toLowerCase()}`, 'library.setSort', { sort })),
    ...FILTER_KEYS.flatMap((key) =>
      filterOptions(key, values).map((o) =>
        item('Filter', `Filter ${FILTERS[key].label.toLowerCase()} ${o.phrase ?? o.label}`, 'library.filter', {
          [key]: o.value,
        }),
      ),
    ),
    item('Filter', 'Clear filters', 'library.clearFilters'),
    ...SURROUNDS.flatMap((value) => [
      item('View', `Review surround ${value}`, 'view.setSurround', { which: 'review', value }, 'view.cycleSurround'),
      item('View', `Edit surround ${value}`, 'view.setSurround', { which: 'edit', value }, 'view.cycleSurround'),
    ]),
    item('View', 'Review roll', 'review.open', undefined, 'view.toggleEdit'),
    item('View', 'Edit frame', 'edit.open', undefined, 'view.toggleEdit'),
    item('View', 'Shortcut sheet', 'shortcuts.toggle'),
    // Several frames (FR-ROLL-03, FR-GEO-08).
    ...(screen === 'scan' || screen === 'detail'
      ? [
          item('Frame', 'Sync selection', 'select.sync'),
          item('Frame', 'Crop and rotation to the selected frames', 'geometry.toSelection'),
          item('Frame', 'Crop and rotation to every frame', 'geometry.toRoll'),
        ]
      : []),
    ...(screen === 'detail'
      ? [
          item('Frame', 'Pick neutral…', 'edit.pickNeutral'),
          item('Frame', 'Sample the film base…', 'edit.sampleBase'),
          item('Frame', 'Reset colour', 'edit.resetColour'),
          item('Frame', 'Hide or show the sidebar', 'edit.toggleSidebar'),
        ]
      : []),
    item('Preferences', 'Preferences…', 'prefs.open'),
    item('Preferences', 'Change keys…', 'keymap.open'),
    item('Preferences', 'Export the key map…', 'keymap.export'),
    item('Preferences', 'Import a key map…', 'keymap.import'),
    // Only found by searching: no page lists them on its own.
    item('Preferences', 'Use the Letters keys', 'prefs.setKeys', { keys: 'letters' }),
    item('Preferences', 'Use the Numpad keys', 'prefs.setKeys', { keys: 'numpad' }),
    item(
      'Preferences',
      prefs.steps.invertDensity ? 'Density keys: +D darkens' : 'Density keys: +D lightens',
      'prefs.invertDensity',
    ),
    item(
      'Preferences',
      prefs.steps.invertColor ? 'Colour keys: +C adds cyan' : 'Colour keys: +C removes cyan',
      'prefs.invertColor',
    ),
    item('Edit', 'Undo', onScan ? 'frame.undo' : 'library.undo'),
    item('Edit', 'Redo', onScan ? 'frame.redo' : 'library.redo'),
    ...(r
      ? [
          item('This roll', `New scan of ${r.name}…`, 'roll.newScan'),
          item('This roll', `Duplicate the selected variant of ${r.name}`, 'roll.newVariant'),
          item('This roll', `New variant of ${r.name} from auto`, 'roll.newVariantFromAuto'),
          item('This roll', 'Delete selected variant…', 'roll.deleteVariant'),
          item('This roll', `Edit ${r.name}`, 'roll.edit', { id: r.id }, 'roll.editFields'),
          item('This roll', `Remove ${r.name} from library…`, 'roll.remove', { id: r.id }),
          ...(offline ? [item('This roll', `Locate drive for ${r.name}…`, 'roll.locate', { id: r.id })] : []),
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

type PaletteFor = Pick<AppState, 'rollId' | 'screen' | 'mode' | 'sleeveOpen'>;

/** The palette's context, from the stores. */
export function paletteContext(st: PaletteFor, d: PaletteData): PaletteContext {
  const roll = (st.rollId ? d.rolls[st.rollId] : undefined) ?? d.rolls[d.order[0]];
  return {
    rolls: d.order.map((id) => d.rolls[id]),
    roll,
    offline: !!roll && isOffline(roll, d.offline),
    values: d.view?.values ?? { stocks: [], cameras: [], years: [] },
    screen: st.screen,
    // The palette takes the place of any overlay: the page's, or its mode's.
    scopes: stateScopes({ ...st, overlay: null }),
    prefs: preferences(d),
  };
}

/** What the palette lists right now. */
export const visiblePalette = (st: AppState) =>
  filterPalette(paletteItems(paletteContext(st, useData.getState())), st.palette.q, st.screen);

const s = () => useApp.getState();
const move = (d: number) => {
  const n = visiblePalette(s()).length;
  s().setPaletteHi(Math.max(0, Math.min(n - 1, Math.min(s().palette.hi, n - 1) + d)));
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
