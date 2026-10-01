// The command palette (`:` or Ctrl K): every entry runs a command. Static
// entries come from the list below, per-roll and per-value entries from the
// current library. With no query, only the groups relevant to the page show.
import { FACETS, SORTS } from '../domain/library';
import type { Roll, Screen, Surround } from '../domain/types';
import { rankings, searchWords } from '../lib/search';
import { curRoll, useApp, type AppState } from '../store/app';
import { defineCommands } from './define';
import type { ArgsOf, CommandId } from './index';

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
  library: ['Go', 'Roll', 'Library', 'Sort', 'Filter', 'Edit'],
  roll: ['This roll', 'Go', 'Roll', 'Edit'],
  import: ['Go', 'Roll'],
  scan: ['View', 'This roll', 'Go', 'Edit', 'Roll'],
  detail: ['View', 'This roll', 'Go', 'Edit', 'Roll'],
};

const SURROUNDS: Surround[] = ['black', 'dark', 'mid'];

/** Every palette entry for the current library and roll. */
export function paletteItems(rolls: Roll[], r: Roll): PaletteItem[] {
  return [
    item('Go', 'Library', 'nav.library'),
    item('Go', 'Import a roll…', 'import.open'),
    item('Go', 'Export…', 'export.open'),
    item('Go', 'Back one level', 'nav.up'),
    ...rolls.flatMap((x) => [
      item('Roll', `Scan ${x.name}`, 'scan.open', { id: x.id }),
      item('Roll', `Roll page ${x.name}`, 'rollPage.open', { id: x.id }),
      item('Roll', `Sleeve page ${x.name}`, 'sleeve.open', { id: x.id }),
    ]),
    item('Library', 'Search…', 'library.search'),
    item('Library', 'View strips', 'library.setView', { view: 'strips' }, 'library.toggleView'),
    item('Library', 'View sleeves', 'library.setView', { view: 'sleeve' }, 'library.toggleView'),
    ...SORTS.map((o) => item('Sort', `Sort by ${o.label.toLowerCase()}`, 'library.setSort', { sort: o.key })),
    ...FACETS.flatMap((f) =>
      f.options(rolls).map((o) =>
        item('Filter', `Filter ${f.label.toLowerCase()} ${o.phrase ?? o.label}`, 'library.filter', {
          key: f.key,
          value: o.value,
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
    item('Edit', 'Undo', 'edit.undo'),
    item('This roll', `New scan of ${r.name}…`, 'roll.newScan'),
    item('This roll', `New variant of ${r.name}`, 'roll.newVariant'),
    item('This roll', 'Delete selected variant…', 'roll.deleteVariant'),
    item('This roll', `Edit ${r.name}`, 'roll.edit', { id: r.id }, 'roll.editFields'),
    item('This roll', `Remove ${r.name} from library…`, 'roll.remove', { id: r.id }),
    ...(r.offline ? [item('This roll', `Locate drive for ${r.name}…`, 'roll.locate', { id: r.id })] : []),
  ];
}

/** With a query, the entries matching every word, best first; without one, this page's groups in order. */
export function filterPalette(all: PaletteItem[], q: string, screen: Screen): PaletteItem[] {
  if (q.trim()) return searchWords(all, q, [(c) => c.label, (c) => c.group], rankings.ACRONYM);
  const ctx = CONTEXT[screen];
  return all.filter((c) => ctx.includes(c.group)).sort((x, y) => ctx.indexOf(x.group) - ctx.indexOf(y.group));
}

/** What the palette lists right now. */
export const visiblePalette = (st: AppState) =>
  filterPalette(paletteItems(st.rolls, curRoll(st)), st.palette.q, st.screen);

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
