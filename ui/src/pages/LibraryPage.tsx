import { useCallback, useEffect, useEffectEvent, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { Button } from '../components/atoms';
import { KeyHintLine } from '../components/molecules';
import { EmptyLibrary, FilterBar, LibraryRollRow, SleevePage, TopBar } from '../components/organisms';
import { ScreenLayout } from '../components/templates/ScreenLayout';
import { VirtualScroller } from '../components/templates/VirtualScroller';
import { shotText } from '../domain/dates';
import { fmt } from '../domain/formats';
import { bandOf, scrollToShow, SLEEVES, sleevesLayout, stripsLayout } from '../domain/libraryLayout';
import { isOffline, libraryRowInfo, scansOf, summaryFrames, variantOf } from '../domain/rolls';
import type { LibView } from '../domain/types';
import { resolveHints, show, type HintSpec } from '../keys/hints';
import { screenScopes } from '../keys/scopes';
import { useInnerSize } from '../lib/size';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { useLibList } from '../store/hooks';

/** Where each view was scrolled to, kept while the library is away. */
const scrolledTo: Record<LibView, number> = { strips: 0, sleeve: 0 };

export function LibraryPage() {
  const list = useLibList();
  const isEmpty = useData((d) => d.order.length === 0);
  const setups = useData((d) => d.setups);
  const flats = useData((d) => d.flats);
  const offline = useData((d) => d.offline);
  const libView = useApp((s) => s.libView);
  const libSel = useApp((s) => s.libSel);
  const sort = useApp((s) => s.query.sort);
  const clearFilters = useApp.getState().clearFilters;
  const sel = Math.min(libSel, Math.max(0, list.length - 1));

  const rows = useMemo(
    () =>
      list.map((roll, i) => {
        const { scan, variant } = variantOf(scansOf(roll, setups, flats), roll.pick);
        const format = fmt(roll.format);
        return {
          roll,
          scan,
          variant,
          format,
          frames: summaryFrames(scan, variant),
          offline: isOffline(roll, offline),
          info: libraryRowInfo(list, roll, i, sort, format.label, shotText(roll.shot)),
        };
      }),
    [list, sort, setups, flats, offline],
  );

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
            rows.map((r) => ({ format: r.format, dayHeading: !!r.info.dayHeading, grouped: r.info.grouped })),
          )
        : sleevesLayout(rows.length, size.width),
    [libView, rows, size.width],
  );
  // Each strip scrolls sideways (FR-LIB-07) without being a scroller of its
  // own: in WebKit, every one of those costs a layer as it scrolls into view
  // (NFR-PERF-08). A sideways wheel or trackpad, or Shift and the wheel,
  // moves the strip under the pointer.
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
  // Back where the view was, then the selection in view: when it moves, the
  // view switches or the pages reflow, not when the list was scrolled away.
  useLayoutEffect(() => {
    if (scroller.current) scroller.current.scrollTop = scrolledTo[libView];
  }, [element, libView]);
  // At the layout and height as they are: a resize alone doesn't move it.
  const showSelection = useEffectEvent(() => {
    const el = scroller.current;
    if (!el) return;
    const to = scrollToShow(layout, bandOf(layout, sel), el.scrollTop, size.height);
    if (to !== null) el.scrollTop = to;
  });
  useLayoutEffect(() => showSelection(), [element, sel, libView, layout.columns]);
  const totalFrames = rows.reduce((t, x) => t + x.frames.length, 0);
  const hints: HintSpec[] = [
    { keys: ['library.down', 'library.up'], family: 'letter', label: 'roll' },
    { keys: ['library.left', 'library.right'], family: 'letter', label: libView === 'sleeve' ? 'page' : 'scroll' },
    { keys: ['library.first', 'library.last'], label: 'top / end' },
    show('library.openRoll', 'roll page'),
    show('library.openScan', 'scan'),
    show('library.openSleeve', 'sleeve'),
    show('library.toggleView', libView === 'sleeve' ? 'strips' : 'sleeves'),
    { keys: ['library.search'], family: 'named', label: 'search' },
    { keys: ['palette.open'], family: 'named', label: 'commands' },
    show('shortcuts.toggle', 'keys'),
  ];

  return (
    <ScreenLayout
      label="Library"
      header={
        <>
          <TopBar count={`${list.length} rolls · ${totalFrames} frames`} />
          <FilterBar />
        </>
      }
      footer={<KeyHintLine hints={resolveHints(hints, screenScopes('library'))} />}
    >
      {isEmpty ? (
        <EmptyLibrary />
      ) : list.length === 0 ? (
        <div className="flex flex-1 flex-col items-center justify-center gap-2.5">
          <div className="text-heading font-medium">No rolls match</div>
          <Button onClick={clearFilters}>Clear filters and search</Button>
        </div>
      ) : (
        <VirtualScroller
          ref={attach}
          name="lib"
          data-screen-label={libView === 'sleeve' ? 'Library sleeves' : undefined}
          className="flex-1"
          layout={layout}
          height={size.height}
          onScroll={(top) => (scrolledTo[libView] = top)}
          band={(b, still) =>
            libView === 'strips' ? (
              <LibraryRollRow
                key={rows[b].roll.id}
                roll={rows[b].roll}
                scan={rows[b].scan?.id}
                variant={rows[b].variant?.id}
                frames={rows[b].frames}
                offline={rows[b].offline}
                idx={b}
                selected={b === sel}
                info={rows[b].info}
                still={still}
              />
            ) : (
              <div
                className="grid h-full"
                style={{
                  gridTemplateColumns: `repeat(${layout.columns}, minmax(0, 1fr))`,
                  columnGap: SLEEVES.gapX,
                  padding: `0 ${SLEEVES.padX}px`,
                }}
              >
                {rows
                  .slice(b * layout.columns, (b + 1) * layout.columns)
                  .map(({ roll, scan, variant, frames, offline, info }, j) => {
                    const i = b * layout.columns + j;
                    return (
                      <SleevePage
                        key={roll.id}
                        roll={roll}
                        scan={scan?.id}
                        variant={variant?.id}
                        frames={frames}
                        offline={offline}
                        idx={i}
                        selected={i === sel}
                        seqText={info.seqText}
                        still={still}
                      />
                    );
                  })}
              </div>
            )
          }
        />
      )}
    </ScreenLayout>
  );
}
