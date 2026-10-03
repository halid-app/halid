// Hooks over the two stores. Zustand selectors must return stable
// references, so anything computed (lists, counts) is memoised from the raw
// slices here, or selected with `useShallow`.
import { useMemo } from 'react';
import { useShallow } from 'zustand/react/shallow';
import type { BeforeShows, FrameId, FrameState, RollEntry, RollId } from '../backend/contract.gen';
import { scansOf, summaryFrames, variantOf } from '../domain/rolls';
import { useApp } from './app';
import { preferences, useData } from './data';

/** The roll on show: the roll page's or the open scan's, else the library's first. */
export const useCurRoll = (): RollEntry | undefined => {
  const id = useApp((s) => s.rollId);
  return useData((d) => (id ? d.rolls[id] : undefined) ?? d.rolls[d.order[0]]);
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
  const ids = useData((d) => d.view?.rolls);
  const rolls = useData((d) => d.rolls);
  return useMemo(() => (ids ?? []).flatMap((id) => (rolls[id] ? [rolls[id]] : [])), [ids, rolls]);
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
export const useOpenStates = (): FrameState[] =>
  useData(useShallow((d) => (d.open ? d.open.frameIds.map((id) => d.frames[id]?.edit.state ?? 'auto') : [])));

/** The active frame, clamped to the open scan. */
export function useActive() {
  const active = useApp((s) => s.active);
  const ids = useData((d) => d.open?.frameIds);
  const n = ids?.length ?? 0;
  const index = Math.max(0, Math.min(n - 1, active));
  return { index, id: ids?.[index] };
}
