import { useEffect, useMemo } from 'react';
import { Button } from '../components/atoms';
import { KeyHintLine } from '../components/molecules';
import { EmptyLibrary, FilterBar, LibraryRollRow, SleevePage, TopBar } from '../components/organisms';
import { ScreenLayout } from '../components/templates/ScreenLayout';
import { shotText } from '../domain/dates';
import { fmt } from '../domain/formats';
import { isOffline, libraryRowInfo, scansOf, summaryFrames, variantOf } from '../domain/rolls';
import { resolveHints, show, type HintSpec } from '../keys/hints';
import { screenScopes } from '../keys/scopes';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { useLibList } from '../store/hooks';

/** Scroll the selected roll into view inside the library scroller. */
function useScrollSelection(sel: number, view: string) {
  useEffect(() => {
    const id = requestAnimationFrame(() => {
      const el = document.querySelector<HTMLElement>(`[data-roll-row="${sel}"]`);
      const sc = document.querySelector<HTMLElement>('[data-scroller="lib"]');
      if (!el || !sc) return;
      const top = el.offsetTop - sc.offsetTop;
      if (top < sc.scrollTop || top + el.offsetHeight > sc.scrollTop + sc.clientHeight) sc.scrollTop = top - 8;
    });
    return () => cancelAnimationFrame(id);
  }, [sel, view]);
}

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
  useScrollSelection(sel, libView);

  const rows = useMemo(
    () =>
      list.map((roll, i) => {
        const { scan, variant } = variantOf(scansOf(roll, setups, flats), roll.pick);
        return {
          roll,
          scan,
          variant,
          frames: summaryFrames(scan, variant),
          offline: isOffline(roll, offline),
          info: libraryRowInfo(list, roll, i, sort, fmt(roll.format).label, shotText(roll.shot)),
        };
      }),
    [list, sort, setups, flats, offline],
  );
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
      ) : libView === 'strips' ? (
        <div data-scroller="lib" className="flex-1 overflow-auto pt-2 pb-10">
          {rows.map(({ roll, scan, variant, frames, offline, info }, i) => (
            <LibraryRollRow
              key={roll.id}
              roll={roll}
              scan={scan?.id}
              variant={variant?.id}
              frames={frames}
              offline={offline}
              idx={i}
              selected={i === sel}
              info={info}
            />
          ))}
        </div>
      ) : (
        <div
          data-screen-label="Library sleeves"
          data-scroller="lib"
          className="grid flex-1 grid-cols-[repeat(auto-fill,minmax(340px,1fr))] content-start gap-x-7 gap-y-8 overflow-auto px-6 pt-7 pb-12"
        >
          {rows.map(({ roll, scan, variant, frames, offline, info }, i) => (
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
            />
          ))}
        </div>
      )}
    </ScreenLayout>
  );
}
