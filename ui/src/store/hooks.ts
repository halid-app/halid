// Derived-state hooks. Zustand selectors must return stable references, so
// anything computed (lists, counts) is memoised from the raw slices here.
import { useMemo } from 'react';
import { libraryList } from '../domain/library';
import { pickFrames, variantAt } from '../domain/rolls';
import { curFrames, curRoll, useApp } from './app';

export const useCurRoll = () => useApp(curRoll);
export const useCurFrames = () => useApp(curFrames);

/** The open scan and variant: the viewed one in Review/Edit, the pick elsewhere. */
export const useCurVariant = () => {
  const roll = useCurRoll();
  const screen = useApp((s) => s.screen);
  const view = useApp((s) => s.view);
  const ref = screen === 'scan' || screen === 'detail' ? view : roll.pick;
  return useMemo(() => variantAt(roll, ref), [roll, ref]);
};

export function useLibList() {
  const rolls = useApp((s) => s.rolls);
  const search = useApp((s) => s.search);
  const filters = useApp((s) => s.filters);
  const sort = useApp((s) => s.sort);
  return useMemo(() => libraryList(rolls, { search, filters, sort }), [rolls, search, filters, sort]);
}

export const usePickFrames = (id: string) => {
  const roll = useApp((s) => s.rolls.find((r) => r.id === id));
  return roll ? pickFrames(roll) : [];
};
