import {
  useCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from 'react';
import { runCommand } from '../commands';
import { Button, KeyHintLine, ScreenLayout } from '../ui';
import { EmptyLibrary } from '../features/library/EmptyLibrary';
import { FilterBar } from '../features/library/FilterBar';
import { LibraryRollRow } from '../features/library/LibraryRollRow';
import { MonthHeading } from '../features/library/MonthHeading';
import { MonthRail } from '../features/library/MonthRail';
import { SleevePage } from '../features/library/SleevePage';
import { TopBar } from '../features/library/TopBar';
import { VirtualScroller } from '../features/library/VirtualScroller';
import { shotText } from '../domain/dates';
import { fmt } from '../domain/formats';
import {
  pageWidths,
  rollSpan,
  rowMonths,
  scrollToShow,
  scrollToTop,
  SLEEVES,
  sleevesLayout,
  stripsLayout,
} from '../domain/libraryLayout';
import { activeFilterCount, countText, filteringText, isFiltered, NO_VALUES } from '../domain/library';
import { libraryMonths, wantsRail, type Month } from '../domain/months';
import {
  gonePlace,
  isOffline,
  libraryRowInfo,
  offlineText,
  placeText,
  scansOf,
  summaryFrames,
  variantOf,
  type LibraryRoll,
} from '../domain/rolls';
import type { LibView } from '../domain/types';
import { helpHint, resolveHints, show, type HintSpec } from '../keys/hints';
import { SCREEN_SCOPES } from '../keys/scopes';
import { cn } from '../lib/cn';
import { useInnerSize } from '../lib/size';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { useLibList } from '../store/hooks';
import { GoneBanner } from '../features/app/PageHeader';
import { StatusLine } from '../features/app/StatusLine';

/** Where each view was scrolled to, kept while the library is away. */
const scrolledTo: Record<LibView, number> = { strips: 0, sleeve: 0 };

export function LibraryPage() {
  const list = useLibList();
  const total = useData((d) => d.order.length);
  const isEmpty = total === 0;
  const setups = useData((d) => d.setups);
  const flats = useData((d) => d.flats);
  const offline = useData((d) => d.offline);
  const view = useData((d) => d.view);
  const libView = useApp((s) => s.libView);
  const libSel = useApp((s) => s.libSel);
  const libFrame = useApp((s) => s.libFrame);
  const jumps = useApp((s) => s.libJumps);
  const query = useApp((s) => s.query);
  const sort = query.sort;
  // Asked for, or a filter is on: it has something to show.
  const filtersShown = useApp((s) => s.libFilters || activeFilterCount(s.query.filters) > 0);
  const sel = Math.min(libSel, Math.max(0, list.length - 1));

  const rows = useMemo(
    () =>
      list.map((roll, i): LibraryRoll => {
        const scans = scansOf(roll, setups, flats);
        const { scan, variant } = variantOf(scans, roll.pick);
        const format = fmt(roll.format);
        const place = gonePlace(view, roll.id);
        return {
          roll,
          scan,
          variant,
          format,
          frames: summaryFrames(scan, variant),
          offline: !isOffline(view, roll.id)
            ? null
            : place
              ? { text: placeText(place), locate: false }
              : { text: offlineText(scans, scan, offline), locate: true },
          info: libraryRowInfo(list, roll, i, {
            sort,
            formatLabel: format.label,
            shot: shotText(roll.shot),
            stockNamed: !!view?.stockNamed.includes(roll.id),
            cameraShown: !!view?.cameraShown.includes(roll.id),
            dayPlace: view?.dayPlace[roll.id],
          }),
        };
      }),
    [list, sort, setups, flats, offline, view],
  );
  const months = useMemo(() => libraryMonths(view), [view]);
  const railed = wantsRail(months, list.length);

  // Only the rolls near the screen are drawn: the layout places every one.
  const scroller = useRef<HTMLDivElement | null>(null);
  const [element, setElement] = useState<HTMLDivElement | null>(null);
  const attach = useCallback((el: HTMLDivElement | null) => {
    scroller.current = el;
    setElement(el);
  }, []);
  const size = useInnerSize(element);
  useEffect(() => useApp.getState().setLibWidth(size.width), [size.width]);
  const layout = useMemo(
    () =>
      libView === 'strips'
        ? stripsLayout(
            rows.map((r) => ({ format: r.format, tight: r.info.tight })),
            months,
          )
        : sleevesLayout(
            pageWidths(
              rows.map((r) => ({ format: r.format, frames: r.frames.length })),
              size.width,
            ),
            size.width,
            months,
          ),
    [libView, rows, months, size.width],
  );
  // Strips aren't scrollers: in WebKit each costs a layer as it scrolls into view (NFR-PERF-08).
  useEffect(() => {
    if (!element) return;
    const wheel = (e: WheelEvent) => {
      const unit = e.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1;
      const [dx, dy] = e.shiftKey && !e.deltaX ? [e.deltaY, 0] : [e.deltaX, e.deltaY];
      const strip = e.target instanceof Element ? e.target.closest<HTMLElement>('[data-strip]') : null;
      if (!strip || Math.abs(dx) <= Math.abs(dy)) return;
      strip.scrollLeft += dx * unit;
      e.preventDefault();
    };
    element.addEventListener('wheel', wheel, { passive: false });
    return () => element.removeEventListener('wheel', wheel);
  }, [element]);
  // A roll pressed is under the pointer: scrolling it into view would move it from under the click (#712).
  const pressing = useRef(false);
  useEffect(() => {
    if (!element) return;
    const press = () => (pressing.current = true);
    const release = () => (pressing.current = false);
    element.addEventListener('pointerdown', press, true);
    window.addEventListener('pointerup', release, true);
    window.addEventListener('pointercancel', release, true);
    return () => {
      element.removeEventListener('pointerdown', press, true);
      window.removeEventListener('pointerup', release, true);
      window.removeEventListener('pointercancel', release, true);
    };
  }, [element]);
  // Back where the view was; the selection comes into view only when it moves, the view switches or pages reflow.
  useLayoutEffect(() => {
    if (scroller.current) scroller.current.scrollTop = scrolledTo[libView];
  }, [element, libView]);
  // A resize alone doesn't move it; a jump to a month puts it at the top.
  const jumped = useRef(jumps);
  const showSelection = useEffectEvent(() => {
    const el = scroller.current;
    if (!el) return;
    const span = rollSpan(layout, sel);
    const to =
      jumps !== jumped.current
        ? scrollToTop(layout, span[0], size.height)
        : pressing.current
          ? null
          : scrollToShow(layout, span, el.scrollTop, size.height);
    jumped.current = jumps;
    if (to !== null) el.scrollTop = to;
  });
  useLayoutEffect(() => showSelection(), [element, sel, jumps, libView, layout.columns]);
  const totalFrames = rows.reduce((t, x) => t + x.frames.length, 0);
  const commands: HintSpec = { keys: ['palette.open'], family: 'named', label: 'commands' };
  const keys = show('shortcuts.toggle', 'keys');
  const finding: HintSpec[] = [
    { keys: ['library.search'], family: 'named', label: 'search' },
    show('library.toggleFilters', 'filters'),
  ];
  // The way into every other command drops last, after Help; then the keys nobody guesses, before the ones learnt on the first press.
  const hints: HintSpec[] = isEmpty
    ? [commands, keys]
    : list.length === 0
      ? [commands, ...finding, keys]
      : [
          commands,
          ...finding,
          show('library.toggleView', libView === 'sleeve' ? 'strips' : 'sleeves'),
          show('library.openRoll', 'roll page'),
          show('library.openScan', 'scan'),
          show('library.openSleeve', 'sleeve'),
          { keys: ['library.down', 'library.up'], family: 'letter', label: 'roll' },
          {
            keys: ['library.left', 'library.right'],
            family: 'letter',
            label: libView === 'sleeve' ? 'page' : 'frame',
          },
          { keys: ['library.first', 'library.last'], label: 'top / end' },
          ...(months && months.length > 1
            ? [{ keys: ['library.previousMonth', 'library.nextMonth'], label: 'month' } as const]
            : []),
          keys,
        ];

  return (
    <ScreenLayout
      label="Library"
      header={<TopBar count={countText(list.length, total, totalFrames, isFiltered(query))} empty={isEmpty} />}
      banner={view?.gone.map((place) => (
        <GoneBanner key={place.path} place={place} onLocate={() => runCommand('roll.locate', { id: place.rolls[0] })} />
      ))}
      footer={
        <KeyHintLine help={helpHint()} hints={resolveHints(hints, SCREEN_SCOPES.library)} status={<StatusLine />} />
      }
    >
      {/* The view's first stops, so Tab goes into the filters before the rolls (SPEC FR-KEY-10). */}
      {!isEmpty && filtersShown && <FilterBar />}
      {isEmpty ? (
        <EmptyLibrary />
      ) : list.length === 0 ? (
        <div className="flex flex-1 flex-col items-center justify-center gap-2.5 px-6">
          <div className="text-heading font-medium">No rolls match</div>
          <div className="max-w-full truncate text-fg-secondary">{filteringText(query, view?.values ?? NO_VALUES)}</div>
          <Button onClick={() => runCommand('library.clearFilters')}>Clear filters and search</Button>
        </div>
      ) : (
        <div className="flex min-h-0 flex-1">
          <VirtualScroller
            ref={attach}
            name="lib"
            data-screen-label={libView === 'sleeve' ? 'Library sleeves' : undefined}
            // With the rail, it is the scroll bar.
            className={cn('min-w-0 flex-1', railed && '[scrollbar-width:none] [&::-webkit-scrollbar]:hidden')}
            layout={layout}
            height={size.height}
            onScroll={(top) => (scrolledTo[libView] = top)}
            band={(b, still) => {
              const { month, first, count } = layout.bands[b];
              if (month !== null)
                return (
                  <MonthHeading
                    month={months![month]}
                    className={libView === 'strips' ? 'pt-3.25 pr-6 pl-9' : 'px-6'}
                  />
                );
              return libView === 'strips' ? (
                <LibraryRollRow
                  key={rows[first].roll.id}
                  row={rows[first]}
                  idx={first}
                  selected={first === sel}
                  marked={first === sel && libFrame?.roll === rows[first].roll.id ? libFrame.index : undefined}
                  headed={layout.bands[b - 1]?.month != null}
                  still={still}
                />
              ) : (
                <SleeveRow
                  months={months}
                  first={first}
                  count={count}
                  width={size.width}
                  page={(row, i, w) => (
                    <SleevePage key={row.roll.id} row={row} idx={i} width={w} selected={i === sel} still={still} />
                  )}
                  rows={rows}
                />
              );
            }}
          />
          {railed && (
            <MonthRail
              months={months!}
              layout={layout}
              scroller={element}
              height={size.height}
              onGo={(m) => useApp.getState().setLibSel(months![m].first, true)}
            />
          )}
        </div>
      )}
    </ScreenLayout>
  );
}

/** A row of sleeve pages, each as wide as its film, with the months that start in it named over their pages (FR-LIB-14). */
function SleeveRow({
  months,
  first,
  count,
  width,
  rows,
  page,
}: {
  months: readonly Month[] | null;
  first: number;
  count: number;
  width: number;
  rows: readonly LibraryRoll[];
  page: (row: LibraryRoll, i: number, width: number) => ReactNode;
}) {
  const widths = pageWidths(
    rows.slice(first, first + count).map((r) => ({ format: r.format, frames: r.frames.length })),
    width,
  );
  const spans = rowMonths(months, first, count);
  const named = spans.some((m) => m.starts);
  // Without months, the row is one run of pages.
  const runs = spans.length ? spans : [{ month: -1, from: 0, to: count, starts: false }];
  return (
    <div className="flex h-full items-start" style={{ padding: `0 ${SLEEVES.padX}px`, columnGap: SLEEVES.gapX }}>
      {runs.map((m) => (
        <div key={m.from} className="flex flex-none flex-col">
          {named && (
            <div className="flex-none" style={{ height: SLEEVES.label }}>
              {m.starts && <MonthHeading month={months![m.month]} className="pb-3" />}
            </div>
          )}
          <div className="flex" style={{ columnGap: SLEEVES.gapX }}>
            {rows
              .slice(first + m.from, first + m.to)
              .map((row, j) => page(row, first + m.from + j, widths[m.from + j]))}
          </div>
        </div>
      ))}
    </div>
  );
}
