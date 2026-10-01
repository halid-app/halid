// Library and sleeve-page commands.
import type { FacetKey, SortKey } from '../domain/library';
import type { LibView } from '../domain/types';
import { libList, useApp } from '../store/app';
import { focusById, IDS } from '../store/dom';
import { defineCommands } from './define';

const s = () => useApp.getState();
const list = () => libList(s());
const hasRolls = () => list().length > 0;
const selected = () => list()[Math.min(s().libSel, list().length - 1)];
const select = (i: number) => s().setLibSel(Math.max(0, Math.min(list().length - 1, i)));

/** Sleeve pages flow in a grid (minmax(340px, 1fr), 28px gaps, 24px padding): rows of this many. */
const SLEEVE_MIN = 340;
const SLEEVE_GAP = 28;
const sleeveColumns = () => Math.max(1, Math.floor((window.innerWidth - 48 + SLEEVE_GAP) / (SLEEVE_MIN + SLEEVE_GAP)));

/** j/k move by roll, or by grid row in the sleeves view. */
const vertical = (direction: 1 | -1) =>
  select(s().libSel + direction * (s().libView === 'sleeve' ? sleeveColumns() : 1));

/** h/l: the previous or next page in sleeves; in strips, scroll the selected roll's strip. */
const horizontal = (direction: 1 | -1) => {
  if (s().libView === 'sleeve') select(s().libSel + direction);
  else document.querySelector(`[data-strip="${selected().id}"]`)?.scrollBy({ left: direction * 420 });
};

/** Page through rolls while the full-size sleeve is open. */
const sleeveStep = (direction: 1 | -1) => {
  const l = list();
  const i = l.findIndex((r) => r.id === s().sleeveOpen);
  if (i < 0) return;
  const j = Math.max(0, Math.min(l.length - 1, i + direction));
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
    title: 'Library view',
    run: (a: { view: LibView }) => (toLibrary(), s().setLibView(a.view)),
  },
  'library.setSort': { title: 'Sort library', run: (a: { sort: SortKey }) => (toLibrary(), s().setSort(a.sort)) },
  'library.filter': {
    title: 'Filter library',
    run: (a: { key: FacetKey; value: string }) =>
      useApp.setState((st) => ({ screen: 'library', libSel: 0, filters: { ...st.filters, [a.key]: a.value } })),
  },
  'library.clearFilters': { title: 'Clear filters', run: () => (toLibrary(), s().clearFilters()) },
  'library.down': { title: 'Next roll', enabled: hasRolls, run: () => vertical(1) },
  'library.up': { title: 'Previous roll', enabled: hasRolls, run: () => vertical(-1) },
  'library.left': { title: 'Scroll strip left / previous page', enabled: hasRolls, run: () => horizontal(-1) },
  'library.right': { title: 'Scroll strip right / next page', enabled: hasRolls, run: () => horizontal(1) },
  'library.first': { title: 'First roll', enabled: hasRolls, run: () => select(0) },
  'library.last': { title: 'Last roll', enabled: hasRolls, run: () => select(Number.MAX_SAFE_INTEGER) },
  'library.toggleView': {
    title: 'Strips ↔ sleeves',
    enabled: hasRolls,
    run: () => s().setLibView(s().libView === 'sleeve' ? 'strips' : 'sleeve'),
  },
  'library.openRoll': { title: 'Open roll page', enabled: hasRolls, run: () => s().openRoll(selected().id) },
  'library.openScan': { title: 'Open scanning', enabled: hasRolls, run: () => s().openScan(selected().id) },
  'library.openSleeve': { title: 'Sleeve page', enabled: hasRolls, run: () => s().openSleeve(selected().id) },

  'sleeve.open': {
    title: 'Sleeve page',
    run: (a: { id: string }) => useApp.setState({ screen: 'library', libView: 'sleeve', sleeveOpen: a.id }),
  },
  'sleeve.openScan': { title: 'Open scanning', run: () => s().openScan(s().sleeveOpen!) },
  'sleeve.openRoll': { title: 'Edit roll page', run: () => s().openRoll(s().sleeveOpen!) },
  'sleeve.previous': { title: 'Previous page', run: () => sleeveStep(-1) },
  'sleeve.next': { title: 'Next page', run: () => sleeveStep(1) },
  'sleeve.close': { title: 'Close', run: () => s().closeSleeve() },
});
