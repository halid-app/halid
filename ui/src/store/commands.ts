// Command palette entries (`:` or Ctrl K). With no query the palette shows
// only the groups relevant to the current page.
import type { Roll, Screen } from '../domain/types';
import { useApp } from './app';
import { focusById, IDS } from './dom';

export interface Command {
  group: string;
  label: string;
  hint: string;
  run: () => void;
}

const CONTEXT: Record<Screen, string[]> = {
  library: ['Go', 'Roll', 'Library', 'Sort', 'Filter', 'Edit'],
  roll: ['This roll', 'Go', 'Roll', 'Edit'],
  import: ['Go', 'Roll'],
  scan: ['View', 'This roll', 'Go', 'Edit', 'Roll'],
  detail: ['View', 'This roll', 'Go', 'Edit', 'Roll'],
};

/** Every command; `rolls` and the current roll `r` supply the per-roll entries. */
export function buildCommands(rolls: Roll[], r: Roll): Command[] {
  const a = useApp.getState();
  const out: Command[] = [];
  const add = (group: string, label: string, run: () => void, hint = '') => out.push({ group, label, run, hint });
  const inLibrary = (fn?: () => void) => () => {
    useApp.setState({ screen: 'library', sleeveOpen: null });
    fn?.();
  };
  const filter =
    <K extends 'process' | 'format' | 'status' | 'camera' | 'year'>(k: K, v: string) =>
    () => {
      useApp.setState((s) => ({ screen: 'library', libSel: 0, filters: { ...s.filters, [k]: v } }));
    };

  add('Go', 'Library', inLibrary(), 'Ctrl L');
  add('Go', 'Import a roll…', () => a.goImport(), 'Ctrl I');
  add('Go', 'Export…', () => a.openExport(), 'Ctrl E');
  add('Go', 'Back one level', () => a.back(), 'Ctrl [');
  for (const x of rolls) {
    add('Roll', `Scan ${x.name}`, () => a.openScan(x.id));
    add('Roll', `Roll page ${x.name}`, () => a.openRoll(x.id));
    add(
      'Roll',
      `Sleeve page ${x.name}`,
      inLibrary(() => useApp.setState({ libView: 'sleeve', sleeveOpen: x.id })),
    );
  }
  add(
    'Library',
    'Search…',
    inLibrary(() => focusById(IDS.librarySearch, 30)),
    '/',
  );
  add(
    'Library',
    'View strips',
    inLibrary(() => a.setLibView('strips')),
    'V',
  );
  add(
    'Library',
    'View sleeves',
    inLibrary(() => a.setLibView('sleeve')),
    'V',
  );
  for (const [v, l] of [
    ['shot', 'shot date'],
    ['scan', 'scan date'],
    ['stock', 'stock'],
    ['name', 'name'],
  ] as const)
    add(
      'Sort',
      `Sort by ${l}`,
      inLibrary(() => a.setSort(v)),
    );
  add('Filter', 'Filter process C-41', filter('process', 'C-41'));
  add('Filter', 'Filter process B&W', filter('process', 'B&W'));
  add('Filter', 'Filter format 35mm', filter('format', '35mm'));
  add('Filter', 'Filter format 120', filter('format', '120'));
  add('Filter', 'Filter status in progress', filter('status', 'progress'));
  add('Filter', 'Filter status done', filter('status', 'done'));
  add('Filter', 'Filter status offline', filter('status', 'offline'));
  for (const c of [...new Set(rolls.map((x) => x.camera))]) add('Filter', `Filter camera ${c}`, filter('camera', c));
  for (const y of [...new Set(rolls.map((x) => x.shotSort.slice(0, 4)))])
    add('Filter', `Filter year ${y}`, filter('year', y));
  add(
    'Filter',
    'Clear filters',
    inLibrary(() => a.clearFilters()),
  );
  for (const v of ['black', 'dark', 'mid'] as const) {
    add('View', `Review surround ${v}`, () => a.setSurround('review', v), 'B');
    add('View', `Edit surround ${v}`, () => a.setSurround('edit', v), 'B');
  }
  add('View', 'Review roll', () => a.openScan(r.id), 'Z');
  add(
    'View',
    'Edit frame',
    () => {
      const s = useApp.getState();
      if (s.screen !== 'scan' && s.screen !== 'detail') s.openScan(r.id);
      useApp.setState({ screen: 'detail' });
    },
    'Z',
  );
  add('View', 'Shortcut sheet', () => a.setOverlay('keys'), '?');
  add('Edit', 'Undo', () => a.undo(), 'Ctrl Z');
  add('This roll', `New scan of ${r.name}…`, () => a.goImport('existing', r.id));
  const onRollPage = (fn: () => void) => () => {
    if (useApp.getState().screen !== 'roll') a.openRoll(r.id);
    setTimeout(fn, 0);
  };
  add(
    'This roll',
    `New variant of ${r.name}`,
    onRollPage(() => useApp.getState().newVariant()),
    'Ctrl D',
  );
  add(
    'This roll',
    'Delete selected variant…',
    onRollPage(() => useApp.getState().askDelVar()),
    '⌫',
  );
  add(
    'This roll',
    `Edit ${r.name}`,
    () => {
      a.openRoll(r.id);
      focusById(IDS.rollName, 50);
    },
    'E',
  );
  add('This roll', `Remove ${r.name} from library…`, () => {
    a.openRoll(r.id);
    a.setOverlay('remove');
  });
  if (r.offline) add('This roll', `Locate drive for ${r.name}…`, () => a.locate(r.id));
  return out;
}

/** Commands matching every token of `q`; with no query, only this page's groups. */
export function filterCommands(all: Command[], q: string, screen: Screen): Command[] {
  const toks = q.toLowerCase().split(/\s+/).filter(Boolean);
  let list = all;
  if (!toks.length) {
    const ctx = CONTEXT[screen];
    list = all.filter((c) => ctx.includes(c.group)).sort((x, y) => ctx.indexOf(x.group) - ctx.indexOf(y.group));
  }
  return list.filter((c) => {
    const hay = `${c.group} ${c.label}`.toLowerCase();
    return toks.every((t) => hay.includes(t));
  });
}

export function runCommand(c: Command | undefined) {
  useApp.getState().closePalette();
  if (c) setTimeout(() => c.run(), 0);
}
