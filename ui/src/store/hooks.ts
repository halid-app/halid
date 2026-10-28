// Hooks over the two stores. Zustand selectors must return stable
// references, so anything computed (lists, counts) is memoised from the raw
// slices here, or selected with `useShallow`.
import { useMemo } from 'react';
import { useShallow } from 'zustand/react/shallow';
import type { BeforeShows, FrameId, FrameState, RollEntry, RollId } from '../backend/contract.gen';
import { assess, EMPTY_HISTOGRAM, histogramData, NOT_RENDERED } from '../domain/exposure';
import { scansOf, summaryFrames, variantOf } from '../domain/rolls';
import { clampIndex } from '../lib/lists';
import { useApp } from './app';
import { frameAt, libraryRolls, openStates, preferences, rollOnShow, useData } from './data';

/** The roll on show: the roll page's or the open scan's, else the library's first. */
export const useCurRoll = (): RollEntry | undefined => {
  const id = useApp((s) => s.rollId);
  return useData((d) => rollOnShow(d, id));
};

export const useRoll = (id: RollId | null | undefined) => useData((d) => (id ? d.rolls[id] : undefined));

/** A roll's scans (newest first), as the roll page lists them. */
export const useScans = (roll: RollEntry | undefined) => {
  const setups = useData((d) => d.setups);
  const flats = useData((d) => d.flats);
  return useMemo(() => (roll ? scansOf(roll, setups, flats) : []), [roll, setups, flats]);
};

/** A roll's pick, and its frames as last summarised. */
export const usePick = (roll: RollEntry | undefined) => {
  const scans = useScans(roll);
  return useMemo(() => {
    const { scan, variant } = variantOf(scans, roll?.pick);
    return { scan, variant, frames: summaryFrames(scan, variant) };
  }, [scans, roll]);
};

/** The rolls the library shows, in order. */
export function useLibList(): RollEntry[] {
  const view = useData((d) => d.view);
  const rolls = useData((d) => d.rolls);
  return useMemo(() => libraryRolls({ view, rolls }), [view, rolls]);
}

export const useOpen = () => useData((d) => d.open);

/** What the active frame shows while `\` is held, as Preferences says (FR-VIEW-01); null when it isn't. */
export const useBefore = (): BeforeShows | null => {
  const held = useApp((s) => s.before);
  const shows = useData((d) => preferences(d).before);
  return held ? shows : null;
};

/** One frame of the open scan: a tile subscribes to its own frame only. */
export const useFrame = (id: FrameId | undefined) => useData((d) => (id ? d.frames[id] : undefined));

/** The open scan's frame states, in order; re-renders only when a state changes. */
export const useOpenStates = (): FrameState[] => useData(useShallow(openStates));

/** The active frame, clamped to the open scan. */
export function useActive() {
  const active = useApp((s) => s.active);
  const n = useData((d) => d.open?.frameIds.length ?? 0);
  const index = clampIndex(active, n);
  const id = useData((d) => frameAt(d, index));
  return { index, id };
}

/** The active frame's histogram and verdict, from its latest render; no verdict before one. */
export function useActiveHistogram() {
  const frame = useFrame(useActive().id);
  const stats = frame?.stats;
  return useMemo(() => {
    if (!stats) return { hist: EMPTY_HISTOGRAM, verdict: NOT_RENDERED, rendered: false };
    const hist = histogramData(stats);
    return { hist, verdict: assess(hist), rendered: true };
  }, [stats]);
}
