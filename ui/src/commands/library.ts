// Library and sleeve-page commands.
import type { Filters, RollId, Sort } from '../backend/contract.gen';
import { SORT_KEYS } from '../domain/library';
import { fmt } from '../domain/formats';
import { pageWidths, sleeveRowStep } from '../domain/libraryLayout';
import { libraryMonths, monthOf } from '../domain/months';
import { isOffline, scansOf, summaryFrames, variantOf } from '../domain/rolls';
import type { LibView } from '../domain/types';
import { clampIndex, cycle } from '../lib/lists';
import { useApp } from '../store/app';
import { libraryRolls, selectedRoll, useData } from '../store/data';
import { focusById, IDS } from '../store/dom';
import { defineCommands } from './define';

const s = () => useApp.getState();
const list = () => libraryRolls();
const hasRolls = () => list().length > 0;
// Run only with rolls listed (`hasRolls`).
const selected = () => selectedRoll(useData.getState(), s().libSel)!;
const select = (i: number) => s().setLibSel(clampIndex(i, list().length));

const months = () => libraryMonths(useData.getState().view);
const hasMonths = () => (months()?.length ?? 0) > 1;
const jump = (i: number) => s().setLibSel(i, true);

/** Every listed roll's page width, as the sleeves view lays them out. */
const sleeveWidths = () => {
  const d = useData.getState();
  const pages = list().map((r) => {
    const { scan, variant } = variantOf(scansOf(r, d.setups, d.flats), r.pick);
    return { format: fmt(r.format), frames: summaryFrames(scan, variant).length };
  });
  return pageWidths(pages, s().libWidth);
};

/** j/k move by roll, or to the nearest page of the row below or above in the sleeves view. */
const vertical = (direction: 1 | -1) =>
  s().libView === 'sleeve'
    ? select(sleeveRowStep(sleeveWidths(), s().libWidth, s().libSel, direction))
    : select(s().libSel + direction);

/** [ and ]: the next month's first roll, or back to this month's first, then the one before. */
const monthStep = (direction: 1 | -1) => {
  const ms = months();
  if (!ms) return;
  const m = monthOf(ms, s().libSel);
  const back = direction < 0 && ms[m].first < s().libSel ? m : m + direction;
  if (ms[back]) jump(ms[back].first);
};

/** The frame marked on the selected roll's strip, if any. */
const markedFrame = () => {
  const f = s().libFrame;
  return f?.roll === selected().id ? f.index : undefined;
};

/** Scrolls a roll's strip so its frame `i` and a frame's width beside it are in view, clear of the edge fades. */
function showFrame(roll: RollId, i: number) {
  const strip = document.querySelector<HTMLElement>(`[data-strip="${roll}"]`);
  const frame = strip?.querySelectorAll('[data-component="StripFrame"]')[i];
  if (!strip || !frame) return;
  const [view, f] = [strip.getBoundingClientRect(), frame.getBoundingClientRect()];
  if (f.left - f.width < view.left) strip.scrollLeft -= view.left - f.left + f.width;
  else if (f.right + f.width > view.right) strip.scrollLeft += f.right + f.width - view.right;
}

/** h/l: the previous or next page in sleeves; in strips, the frame marked on the selected roll's strip (#591). */
const horizontal = (direction: 1 | -1) => {
  if (s().libView === 'sleeve') return select(s().libSel + direction);
  const roll = selected();
  const d = useData.getState();
  const n = variantOf(scansOf(roll, d.setups, d.flats), roll.pick).scan?.frames.length ?? 0;
  if (!n) return;
  // Unmarked, either key marks the first frame.
  const index = clampIndex((markedFrame() ?? -1) + direction, n);
  s().markLibFrame(roll.id, index);
  showFrame(roll.id, index);
};

/** Page through rolls while the full-size sleeve is open. */
const sleeveStep = (direction: 1 | -1) => {
  const l = list();
  const i = l.findIndex((r) => r.id === s().sleeveOpen);
  if (i < 0) return;
  const j = clampIndex(i + direction, l.length);
  s().openSleeve(l[j].id, j);
};

/** Commands that only make sense in the library take you there first. */
const toLibrary = () => useApp.setState({ screen: 'library', sleeveOpen: null });

export const libraryCommands = defineCommands({
  'library.search': {
    title: 'Search library',
    run: () => {
      const away = s().screen !== 'library';
      toLibrary();
      focusById(IDS.librarySearch, away ? 30 : 0);
    },
  },
  'library.setView': {
    title: 'Library layout',
    keywords: ['view'],
    run: (a: { view: LibView }) => (toLibrary(), s().setLibView(a.view)),
  },
  'library.setSort': { title: 'Sort library', run: (a: { sort: Sort }) => (toLibrary(), s().setSort(a.sort)) },
  'library.cycleSort': {
    title: 'Next sort',
    run: () => s().setSort(cycle(SORT_KEYS, s().query.sort, 1)),
  },
  'library.filter': { title: 'Filter library', run: (a: Partial<Filters>) => (toLibrary(), s().setFilter(a)) },
  'library.clearFilters': { title: 'Clear filters', run: () => (toLibrary(), s().clearFilters()) },
  'library.toggleFilters': { title: 'Show or hide the filters', run: () => (toLibrary(), s().toggleLibFilters()) },
  'library.down': { title: 'Next roll', enabled: hasRolls, run: () => vertical(1) },
  'library.up': { title: 'Previous roll', enabled: hasRolls, run: () => vertical(-1) },
  'library.left': { title: 'Previous frame / previous page', enabled: hasRolls, run: () => horizontal(-1) },
  'library.right': { title: 'Next frame / next page', enabled: hasRolls, run: () => horizontal(1) },
  'library.previousMonth': { title: 'Previous month', enabled: hasMonths, run: () => monthStep(-1) },
  'library.nextMonth': { title: 'Next month', enabled: hasMonths, run: () => monthStep(1) },
  'library.goToMonth': {
    title: 'Go to month',
    run: (a: { month: string }) => {
      toLibrary();
      const m = months()?.find((x) => x.key === a.month);
      if (m) jump(m.first);
    },
  },
  'library.first': { title: 'First roll', enabled: hasRolls, run: () => select(0) },
  'library.last': { title: 'Last roll', enabled: hasRolls, run: () => select(Number.MAX_SAFE_INTEGER) },
  'library.toggleView': {
    title: 'Library layout: strips ↔ sleeves',
    enabled: hasRolls,
    run: () => s().setLibView(s().libView === 'sleeve' ? 'strips' : 'sleeve'),
  },
  'library.openRoll': { title: 'Open roll page', enabled: hasRolls, run: () => s().openRoll(selected().id) },
  'library.openScan': {
    title: 'Open scanning',
    enabled: hasRolls,
    run: () => void s().openScan(selected().id, markedFrame()),
  },
  'library.openSleeve': { title: 'Sleeve page', enabled: hasRolls, run: () => s().openSleeve(selected().id) },
  'library.locate': {
    title: 'Locate folder…',
    enabled: () => hasRolls() && isOffline(useData.getState().view, selected().id),
    run: () => void s().locate(selected().id),
  },
  'library.remove': { title: 'Remove from library…', enabled: hasRolls, run: () => s().askRemove(selected().id) },

  'sleeve.open': {
    title: 'Sleeve page',
    run: (a: { id: RollId }) => useApp.setState({ screen: 'library', libView: 'sleeve', sleeveOpen: a.id }),
  },
  'sleeve.openScan': { title: 'Open scanning', run: () => void s().openScan(s().sleeveOpen!) },
  'sleeve.openRoll': { title: 'Open roll page', run: () => s().openRoll(s().sleeveOpen!) },
  'sleeve.previous': { title: 'Previous page', run: () => sleeveStep(-1) },
  'sleeve.next': { title: 'Next page', run: () => sleeveStep(1) },
  'sleeve.close': { title: 'Close', run: () => s().closeSleeve() },
});
