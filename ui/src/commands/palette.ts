// The command palette (FR-KEY-09): what a key reaches here and what's listed by hand, if it would run now.
import type { FilterValues, Preferences, RollEntry } from '../backend/contract.gen';
import { FILTER_KEYS, FILTERS, filterOptions, SORT_KEYS, SORTS } from '../domain/library';
import { libraryMonths, type Month } from '../domain/months';
import { isOffline } from '../domain/rolls';
import { REVIEW_MODE_KEYS, REVIEW_MODES, SURROUND_KEYS, type Screen } from '../domain/types';
import { runnable } from '../keys/dispatcher';
import type { Binding } from '../keys/keymap';
import { IMPORT_SCOPES, stateScopes, type Scope } from '../keys/scopes';
import { referenceLabel } from '../controls/sidebar';
import { clampIndex } from '../lib/lists';
import { rankings, searchWords } from '../lib/search';
import { useApp, type AppState } from '../store/app';
import { frameAt, preferences, rollOnShow, useData, type DataState } from '../store/data';
import { defineCommands } from './define';
import { commandKeywords, commandTitle, isEnabled, releaseOf, type ArgsOf, type CommandId } from './index';

export interface PaletteItem {
  group: string;
  /** The command's title; an item with arguments may say what they are. */
  label: string;
  keywords: readonly string[];
  command: CommandId;
  args?: unknown;
  /** Show the key of this related command as the hint (e.g. `V` toggles the library view). */
  hintFrom?: CommandId;
}

/** Offered wherever, or where one of `in` is in play. */
interface Listed extends PaletteItem {
  in?: readonly Scope[];
}

/** A command's title is its name: only an item with arguments says what they are. */
type ItemOptions<C extends CommandId> = { hintFrom?: CommandId; in?: readonly Scope[] } & (
  { label?: undefined; args?: undefined } | { label: string; args: ArgsOf<C> }
);

const item = <C extends CommandId>(
  group: string,
  command: C,
  { label = commandTitle(command), args, hintFrom, in: scopes }: ItemOptions<C> = {},
): Listed => ({
  group,
  label,
  keywords: commandKeywords(command),
  command,
  args,
  hintFrom,
  ...(scopes && { in: scopes }),
});

/** The groups listed with nothing typed, in order; the key map's settings ('Keys') are found by searching. */
const CONTEXT: Record<Screen, string[]> = {
  library: ['Go', 'Roll', 'Library', 'Sleeve', 'Sort', 'Filter', 'Edit', 'Preferences', 'Help'],
  roll: ['This roll', 'Go', 'Roll', 'Edit', 'Preferences', 'Help'],
  import: ['Import', 'Go', 'Roll', 'Preferences', 'Help'],
  scan: ['Frame', 'View', 'This roll', 'Go', 'Edit', 'Roll', 'Preferences', 'Help'],
  detail: ['Mode', 'Frame', 'View', 'This roll', 'Go', 'Edit', 'Roll', 'Preferences', 'Help'],
};

const GROUPS: Partial<Record<Scope, string>> = {
  library: 'Library',
  sleeve: 'Sleeve',
  roll: 'This roll',
  ...Object.fromEntries(IMPORT_SCOPES.map((s) => [s, 'Import'])),
  selection: 'Frame',
  scan: 'Frame',
  review: 'Frame',
  edit: 'Frame',
  mode: 'Mode',
  global: 'Go',
};

/** Undo and Redo of whichever history a key reaches here: the frame's, a mode's or the library's. */
const EDIT_GROUP: ReadonlySet<CommandId> = new Set([
  'frame.undo',
  'frame.redo',
  'mode.undo',
  'mode.redo',
  'library.undo',
  'library.redo',
]);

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
  rolls: readonly RollEntry[];
  roll: RollEntry | undefined;
  offline: boolean;
  values: FilterValues;
  /** Null when the library isn't sorted by a date. */
  months: Month[] | null;
  scopes: readonly Scope[];
  runnable: readonly Binding[];
  runs: (command: CommandId, args: unknown) => boolean;
  prefs: Preferences;
  /** The frame open in Edit is the roll's frame reference (FR-GEO-11). */
  teaches: boolean;
}

export function paletteItems(ctx: PaletteContext): PaletteItem[] {
  const extras = listed(ctx).filter(
    (e) => (!e.in || e.in.some((s) => ctx.scopes.includes(s))) && ctx.runs(e.command, e.args),
  );
  const has = (command: CommandId) => extras.some((e) => e.command === command && e.args === undefined);
  return [...extras, ...keyed(ctx.runnable).filter((c) => !has(c.command))];
}

/** A key held for as long as it acts (`\`) isn't one to run from a list. */
function keyed(runnable: readonly Binding[]): PaletteItem[] {
  const seen = new Set<CommandId>();
  const out: PaletteItem[] = [];
  for (const b of runnable) {
    if (b.args !== undefined || seen.has(b.command) || NOT_OFFERED.has(b.command) || releaseOf(b.command)) continue;
    seen.add(b.command);
    out.push(item(EDIT_GROUP.has(b.command) ? 'Edit' : (GROUPS[b.scope] ?? 'Go'), b.command));
  }
  return out;
}

/** The entries listed by hand: what has no key here, and each argument a command takes. */
function listed({ rolls, roll: r, offline, values, months, prefs, teaches }: PaletteContext): Listed[] {
  // Review's and Edit's; Edit's alone, as a frame changes only there (FR-LAB-20).
  const onScan = ['scan'] as const;
  const inEdit = ['edit'] as const;
  return [
    item('Go', 'nav.library'),
    item('Go', 'import.open'),
    item('Go', 'import.findScans'),
    item('Go', 'export.open'),
    item('Go', 'export.frame', { in: onScan }),
    item('Go', 'queue.toggle'),
    item('Go', 'export.settings'),
    item('Go', 'queue.clear'),
    item('Help', 'help.open'),
    item('Help', 'guide.open'),
    item('Help', 'welcome.open'),
    item('Help', 'whatsNew.open'),
    item('Help', 'help.report'),
    item('Help', 'app.copyDiagnostics'),
    item('Help', 'help.licences'),
    item('Help', 'updates.check'),
    item('Go', 'nav.up'),
    item('Go', 'setups.open'),
    item('Go', 'recipes.open'),
    item('Go', 'presets.open'),
    item('Go', 'presets.save'),
    item('Go', 'presets.saveAs'),
    item('Go', 'app.quit'),
    item('Frame', 'recipes.save', { in: onScan }),
    ...rolls.flatMap((x) => [
      item('Roll', 'scan.open', { label: `Scan ${x.name}`, args: { id: x.id } }),
      item('Roll', 'rollPage.open', { label: `Roll page ${x.name}`, args: { id: x.id } }),
      item('Roll', 'sleeve.open', { label: `Sleeve page ${x.name}`, args: { id: x.id } }),
    ]),
    item('Library', 'library.search'),
    ...(months ?? []).flatMap((m) =>
      m.key ? [item('Library', 'library.goToMonth', { label: `Go to ${m.label}`, args: { month: m.key } })] : [],
    ),
    item('Library', 'library.setView', {
      label: 'Library layout strips',
      args: { view: 'strips' },
      hintFrom: 'library.toggleView',
    }),
    item('Library', 'library.setView', {
      label: 'Library layout sleeves',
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
    ...REVIEW_MODE_KEYS.map((layout) =>
      item('View', 'review.setLayout', {
        label: `Review layout ${REVIEW_MODES[layout].toLowerCase()}`,
        args: { layout },
        hintFrom: 'review.cycleLayout',
        in: ['review'],
      }),
    ),
    item('View', 'review.open', { hintFrom: 'view.toggleEdit' }),
    item('View', 'edit.open', { hintFrom: 'view.toggleEdit' }),
    item('View', 'shortcuts.toggle'),
    item('Frame', 'select.sync', { in: inEdit }),
    item('Frame', 'geometry.toSelection', { in: inEdit }),
    item('Frame', 'geometry.toRoll', { in: inEdit }),
    item('Frame', 'edit.pickNeutral', { in: inEdit }),
    item('Frame', 'edit.sampleBase', { in: inEdit }),
    item('Frame', 'edit.resetColour', { in: inEdit }),
    item('Frame', 'edit.detectAgain', { in: inEdit }),
    item('Frame', 'edit.resetCrop', { in: inEdit }),
    item('Frame', 'frame.teachRoll', { label: referenceLabel(teaches), args: { teach: !teaches }, in: inEdit }),
    // The ways out of a flat-field the check found fault with, wherever the setup shows (FR-IMP-06); and the setup.
    item('Import', 'import.chooseFlatFile', { in: ['importSetup'] }),
    item('Import', 'import.withoutFlat', { in: ['importSetup'] }),
    item('Import', 'setups.import', { in: ['import'] }),
    // A mode keeps the sidebar's key.
    item('Frame', 'edit.toggleSidebar', { in: ['edit', 'mode'] }),
    item('Frame', 'edit.toggleFilmstrip', { in: ['edit', 'mode'] }),
    item('Preferences', 'prefs.open'),
    item('Preferences', 'keymap.open'),
    // Listed, not only found: no key changes the scale (NFR-ACC-01).
    item('Preferences', 'prefs.scaleUp'),
    item('Preferences', 'prefs.scaleDown'),
    item('Preferences', 'prefs.scaleReset'),
    item('Keys', 'keymap.export'),
    item('Keys', 'keymap.import'),
    item('Keys', 'prefs.setKeys', { label: 'Use the Letters keys', args: { keys: 'letters' } }),
    item('Keys', 'prefs.setKeys', { label: 'Use the Numpad keys', args: { keys: 'numpad' } }),
    // What running it makes of +, in the sheet's words.
    item('Keys', 'prefs.invertDensity', {
      label: `+D makes the picture ${prefs.steps.invertDensity ? 'darker' : 'lighter'}`,
      args: { invert: !prefs.steps.invertDensity },
    }),
    item('Keys', 'prefs.invertColor', {
      label: `+C makes the picture ${prefs.steps.invertColor ? 'more cyan' : 'less cyan'}`,
      args: { invert: !prefs.steps.invertColor },
    }),
    ...(r
      ? [
          item('This roll', 'roll.newScan'),
          item('This roll', 'roll.newVariant'),
          item('This roll', 'roll.newVariantFromAuto'),
          item('This roll', 'roll.deleteVariant'),
          item('This roll', 'roll.edit', { label: `Edit ${r.name}`, args: { id: r.id }, hintFrom: 'roll.editFields' }),
          item('This roll', 'roll.remove', { label: `Remove ${r.name} from library…`, args: { id: r.id } }),
          item('This roll', 'roll.bringBack'),
          item('This roll', 'roll.locateFlat'),
          // A damaged scan's (NFR-REL-02).
          item('This roll', 'roll.startOver'),
          item('This roll', 'roll.revealSettings'),
          ...(offline
            ? [item('This roll', 'roll.locate', { label: `Locate ${r.name}’s folder…`, args: { id: r.id } })]
            : []),
        ]
      : []),
  ];
}

/** One per entry: two rolls may share a name. */
export const itemKey = (c: PaletteItem) => `${c.command} ${JSON.stringify(c.args ?? null)}`;

export function filterPalette(all: PaletteItem[], q: string, screen: Screen): PaletteItem[] {
  if (q.trim()) return searchWords(all, q, [(c) => c.label, (c) => c.group, (c) => [...c.keywords]], rankings.ACRONYM);
  const ctx = CONTEXT[screen];
  return all.filter((c) => ctx.includes(c.group)).sort((x, y) => ctx.indexOf(x.group) - ctx.indexOf(y.group));
}

type PaletteData = Pick<DataState, 'rolls' | 'order' | 'view' | 'preferences' | 'open' | 'frames'>;

type PaletteFor = Pick<
  AppState,
  'rollId' | 'libSel' | 'screen' | 'mode' | 'sleeveOpen' | 'selection' | 'query' | 'active' | 'imp'
>;

export function paletteContext(st: PaletteFor, d: PaletteData): PaletteContext {
  const roll = rollOnShow(d, st);
  // The palette takes the place of any overlay: the page's, or its mode's.
  const scopes = stateScopes({ ...st, overlay: null, failure: null });
  return {
    rolls: d.order.map((id) => d.rolls[id]),
    roll,
    offline: !!roll && isOffline(d.view, roll.id),
    values: d.view?.values ?? { stocks: [], cameras: [], years: [] },
    months: libraryMonths(d.view),
    scopes,
    runnable: runnable(scopes),
    runs: isEnabled,
    prefs: preferences(d),
    teaches: !!d.frames[frameAt(d, st.active) ?? '']?.edit.geometry.teaches,
  };
}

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
